use hdk::prelude::*;
use kinspace_integrity::{AgentEncryptionKey, EncryptedChunk, EntryTypes, FileManifest, Invite, KeyEnvelope, LinkTypes, Membership, Space};
use sha2::{Digest, Sha256};

const CHUNK_BYTES: usize = 256 * 1024;
const MAX_FILE_BYTES: usize = 10 * 1024 * 1024;
const MAX_CHUNK_COUNT: usize = 40;

fn space_key_ref(space_hash: &ActionHash, space_id: &str, epoch: u32) -> XSalsa20Poly1305KeyRef {
    XSalsa20Poly1305KeyRef::from(format!("kinspace-space-{}-{}-epoch-{}", space_hash, space_id, epoch).into_bytes())
}

#[derive(Serialize, Deserialize, Debug)]
pub struct CreateSpaceInput { pub id: String, pub name: String }
#[derive(Serialize, Deserialize, Debug)]
pub struct InviteInput { pub space_hash: ActionHash, pub space_id: String, pub invitee: AgentPubKey, pub epoch: u32 }
#[derive(Serialize, Deserialize, Debug)]
pub struct AcceptInviteInput { pub invite_hash: ActionHash }
#[derive(Serialize, Deserialize, Debug)]
pub struct SpaceRefInput { pub space_hash: ActionHash, pub space_id: String, pub epoch: u32 }
#[derive(Serialize, Deserialize, Debug)]
pub struct PublishKeyInput { pub space_hash: ActionHash, pub space_id: String, pub epoch: u32, pub sender_membership: ActionHash, pub recipient_membership: ActionHash, pub recipient_key_hash: ActionHash, pub recipient: AgentPubKey, pub recipient_x25519: X25519PubKey }
#[derive(Serialize, Deserialize, Debug)]
pub struct UploadInput { pub id: String, pub space_hash: ActionHash, pub space_id: String, pub epoch: u32, pub membership_hash: ActionHash, pub name: String, pub mime_type: String, pub content_hash: String, pub bytes: Vec<u8> }
#[derive(Serialize, Deserialize, Debug)]
pub struct DownloadInput { pub manifest_hash: ActionHash }
#[derive(Serialize, Deserialize, Debug)]
pub struct PublishedFile { pub action_hash: ActionHash, pub manifest: FileManifest }
#[derive(Serialize, Deserialize, Debug)]
pub struct PublishedEncryptionKey { pub action_hash: ActionHash, pub key: AgentEncryptionKey }

fn linked_entries<T: TryFrom<SerializedBytes, Error = SerializedBytesError>>(base: EntryHash, link_type: LinkTypes) -> ExternResult<Vec<(ActionHash, T)>> {
    let links = get_links(LinkQuery::try_new(base, link_type)?, GetStrategy::Network)?;
    let mut result = Vec::new();
    for link in links {
        if let Some(action_hash) = link.target.into_action_hash() {
            if let Some(record) = get(action_hash.clone(), GetOptions::default())? {
                if let Some(value) = record.entry().to_app_option::<T>().map_err(|error| wasm_error!(error))? { result.push((action_hash, value)); }
            }
        }
    }
    Ok(result)
}

fn link_record(base: EntryHash, target: ActionHash, kind: LinkTypes) -> ExternResult<()> {
    create_link(base, target, kind, ())?;
    Ok(())
}

#[hdk_extern]
pub fn create_space(input: CreateSpaceInput) -> ExternResult<ActionHash> {
    let author = agent_info()?.agent_initial_pubkey;
    let value = Space { id: input.id, name: input.name, owner: author, epoch: 1, previous_hash: None, created_at: sys_time()? };
    let hash = create_entry(EntryTypes::Space(value))?;
    link_record(Path::from("kinspace.spaces").path_entry_hash()?, hash.clone(), LinkTypes::Spaces)?;
    Ok(hash)
}

#[hdk_extern]
pub fn list_spaces(_: ()) -> ExternResult<Vec<(ActionHash, Space)>> {
    let all: Vec<(ActionHash, Space)> = linked_entries(Path::from("kinspace.spaces").path_entry_hash()?, LinkTypes::Spaces)?;
    let mut latest: Vec<(ActionHash, Space)> = Vec::new();
    for (hash, space) in all {
        if let Some(existing) = latest.iter_mut().find(|(_, item)| item.id == space.id && item.owner == space.owner) {
            if space.epoch > existing.1.epoch { *existing = (hash, space); }
        } else { latest.push((hash, space)); }
    }
    Ok(latest)
}

#[derive(Serialize, Deserialize, Debug)]
pub struct RotateSpaceInput { pub space_hash: ActionHash }

#[hdk_extern]
pub fn rotate_space_epoch(input: RotateSpaceInput) -> ExternResult<ActionHash> {
    let previous_record = get(input.space_hash.clone(), GetOptions::default())?.ok_or(wasm_error!(WasmErrorInner::Guest("Space not found".into())))?;
    let previous = previous_record.entry().to_app_option::<Space>().map_err(|error| wasm_error!(error))?.ok_or(wasm_error!(WasmErrorInner::Guest("Invalid space record".into())))?;
    let me = agent_info()?.agent_initial_pubkey;
    if previous.owner != me { return Err(wasm_error!(WasmErrorInner::Guest("Only the space owner can rotate access".into()))); }
    let epoch = previous.epoch.checked_add(1).ok_or(wasm_error!(WasmErrorInner::Guest("Space epoch limit reached".into())))?;
    let next = Space { id: previous.id.clone(), name: previous.name, owner: me, epoch, previous_hash: Some(input.space_hash), created_at: sys_time()? };
    let hash = create_entry(EntryTypes::Space(next))?;
    link_record(Path::from("kinspace.spaces").path_entry_hash()?, hash.clone(), LinkTypes::Spaces)?;
    x_salsa20_poly1305_shared_secret_create_random(Some(space_key_ref(&hash, &previous.id, epoch)))?;
    Ok(hash)
}

#[hdk_extern]
pub fn invite_member(input: InviteInput) -> ExternResult<ActionHash> {
    let invite = Invite { space_hash: input.space_hash, space_id: input.space_id.clone(), invitee: input.invitee, epoch: input.epoch, created_at: sys_time()? };
    let hash = create_entry(EntryTypes::Invite(invite))?;
    let anchor = Path::from(format!("kinspace.invites.{}.{}", input.space_id, input.epoch)).path_entry_hash()?;
    link_record(anchor, hash.clone(), LinkTypes::SpaceInvites)?;
    Ok(hash)
}

#[hdk_extern]
pub fn list_my_invites(_: ()) -> ExternResult<Vec<(ActionHash, Invite)>> {
    let me = agent_info()?.agent_initial_pubkey;
    let mut found = Vec::new();
    for (space_hash, space) in list_spaces(())? {
        let anchor = Path::from(format!("kinspace.invites.{}.{}", space.id, space.epoch)).path_entry_hash()?;
        for item in linked_entries::<Invite>(anchor, LinkTypes::SpaceInvites)? {
            if item.1.invitee == me && item.1.space_hash == space_hash && item.1.space_id == space.id && item.1.epoch == space.epoch { found.push(item); }
        }
    }
    Ok(found)
}

#[hdk_extern]
pub fn accept_invite(input: AcceptInviteInput) -> ExternResult<ActionHash> {
    let invite_record = get(input.invite_hash.clone(), GetOptions::default())?.ok_or(wasm_error!(WasmErrorInner::Guest("Invite not found".into())))?;
    let invite = invite_record.entry().to_app_option::<Invite>().map_err(|error| wasm_error!(error))?.ok_or(wasm_error!(WasmErrorInner::Guest("Invalid invite".into())))?;
    let me = agent_info()?.agent_initial_pubkey;
    if invite.invitee != me { return Err(wasm_error!(WasmErrorInner::Guest("Invite belongs to another agent".into()))); }
    let membership = Membership { space_hash: invite.space_hash.clone(), space_id: invite.space_id.clone(), owner: invite_record.action().author().clone(), invite_hash: input.invite_hash, member: me, epoch: invite.epoch, accepted_at: sys_time()? };
    let hash = create_entry(EntryTypes::Membership(membership))?;
    let anchor = Path::from(format!("kinspace.members.{}.{}", invite.space_id, invite.epoch)).path_entry_hash()?;
    link_record(anchor, hash.clone(), LinkTypes::SpaceMembers)?;
    Ok(hash)
}

#[hdk_extern]
pub fn list_members(input: SpaceRefInput) -> ExternResult<Vec<(ActionHash, Membership)>> {
    let anchor = Path::from(format!("kinspace.members.{}.{}", input.space_id, input.epoch)).path_entry_hash()?;
    Ok(linked_entries::<Membership>(anchor, LinkTypes::SpaceMembers)?.into_iter().filter(|(_, member)| member.space_hash == input.space_hash && member.space_id == input.space_id && member.epoch == input.epoch).collect())
}

#[hdk_extern]
pub fn publish_encryption_key(_: ()) -> ExternResult<PublishedEncryptionKey> {
    let me = agent_info()?.agent_initial_pubkey;
    for (action_hash, key) in linked_entries::<AgentEncryptionKey>(Path::from(format!("kinspace.agent_keys.{}", me)).path_entry_hash()?, LinkTypes::AgentKeys)? {
        if key.agent == me { return Ok(PublishedEncryptionKey { action_hash, key }); }
    }
    let key = AgentEncryptionKey { agent: me.clone(), key: create_x25519_keypair()?, created_at: sys_time()? };
    let hash = create_entry(EntryTypes::AgentEncryptionKey(key.clone()))?;
    link_record(Path::from(format!("kinspace.agent_keys.{}", me)).path_entry_hash()?, hash.clone(), LinkTypes::AgentKeys)?;
    Ok(PublishedEncryptionKey { action_hash: hash, key })
}

#[hdk_extern]
pub fn get_encryption_key(agent: AgentPubKey) -> ExternResult<Option<PublishedEncryptionKey>> {
    Ok(linked_entries::<AgentEncryptionKey>(Path::from(format!("kinspace.agent_keys.{}", agent)).path_entry_hash()?, LinkTypes::AgentKeys)?.into_iter().find(|(_, key)| key.agent == agent).map(|(action_hash, key)| PublishedEncryptionKey { action_hash, key }))
}

#[hdk_extern]
pub fn initialize_space_key(input: SpaceRefInput) -> ExternResult<()> {
    let record = get(input.space_hash.clone(), GetOptions::default())?.ok_or(wasm_error!(WasmErrorInner::Guest("Space not found".into())))?;
    let space = record.entry().to_app_option::<Space>().map_err(|error| wasm_error!(error))?.ok_or(wasm_error!(WasmErrorInner::Guest("Invalid space record".into())))?;
    if space.owner != agent_info()?.agent_initial_pubkey || space.id != input.space_id || space.epoch != input.epoch {
        return Err(wasm_error!(WasmErrorInner::Guest("Only the space owner can initialize its key".into())));
    }
    let ref_name = space_key_ref(&input.space_hash, &input.space_id, input.epoch);
    x_salsa20_poly1305_shared_secret_create_random(Some(ref_name))?;
    Ok(())
}

#[hdk_extern]
pub fn share_space_key(input: PublishKeyInput) -> ExternResult<ActionHash> {
    let me = agent_info()?.agent_initial_pubkey;
    let sender_proof = get(input.sender_membership.clone(), GetOptions::default())?.ok_or(wasm_error!(WasmErrorInner::Guest("Sender membership proof not found".into())))?;
    let sender_is_author = sender_proof.action().author() == &me;
    let sender_is_owner = if input.sender_membership == input.space_hash {
        let space = sender_proof.entry().to_app_option::<Space>().map_err(|error| wasm_error!(error))?
            .ok_or(wasm_error!(WasmErrorInner::Guest("Owner proof is not a space record".into())))?;
        sender_is_author && space.owner == me && space.id == input.space_id && space.epoch == input.epoch
    } else { false };
    let sender_is_member = if input.sender_membership != input.space_hash {
        let member = sender_proof.entry().to_app_option::<Membership>().map_err(|error| wasm_error!(error))?
            .ok_or(wasm_error!(WasmErrorInner::Guest("Sender proof is not a membership record".into())))?;
        sender_is_author && member.member == me && member.space_hash == input.space_hash
            && member.space_id == input.space_id && member.epoch == input.epoch
    } else { false };
    if !sender_is_owner && !sender_is_member {
        return Err(wasm_error!(WasmErrorInner::Guest("Only a current space member can share its key".into())));
    }
    let recipient_proof = get(input.recipient_membership.clone(), GetOptions::default())?.ok_or(wasm_error!(WasmErrorInner::Guest("Recipient membership proof not found".into())))?;
    let recipient_member = recipient_proof.entry().to_app_option::<Membership>().map_err(|error| wasm_error!(error))?.ok_or(wasm_error!(WasmErrorInner::Guest("Recipient must accept an invitation first".into())))?;
    if recipient_proof.action().author() != &input.recipient || recipient_member.member != input.recipient
        || recipient_member.space_hash != input.space_hash || recipient_member.space_id != input.space_id || recipient_member.epoch != input.epoch {
        return Err(wasm_error!(WasmErrorInner::Guest("Recipient membership does not match this space epoch".into())));
    }
    let key_ref = space_key_ref(&input.space_hash, &input.space_id, input.epoch);
    let sender_record = publish_encryption_key(())?;
    let sender_key = sender_record.key.key;
    let encrypted_key = x_salsa20_poly1305_shared_secret_export(sender_key.clone(), input.recipient_x25519.clone(), key_ref)?;
    let envelope = KeyEnvelope { space_hash: input.space_hash, space_id: input.space_id.clone(), epoch: input.epoch, sender_membership: input.sender_membership, recipient_membership: input.recipient_membership, sender_key_hash: sender_record.action_hash, recipient_key_hash: input.recipient_key_hash, recipient: input.recipient, sender_x25519: sender_key, recipient_x25519: input.recipient_x25519, encrypted_key };
    let hash = create_entry(EntryTypes::KeyEnvelope(envelope))?;
    let anchor = Path::from(format!("kinspace.keys.{}.{}", input.space_id, input.epoch)).path_entry_hash()?;
    link_record(anchor, hash.clone(), LinkTypes::SpaceKeyEnvelopes)?;
    Ok(hash)
}

#[hdk_extern]
pub fn ingest_my_space_keys(_: ()) -> ExternResult<u32> {
    let me = agent_info()?.agent_initial_pubkey;
    let mut count = 0;
    for (space_hash, space) in list_spaces(())? {
        let anchor = Path::from(format!("kinspace.keys.{}.{}", space.id, space.epoch)).path_entry_hash()?;
        for (_, envelope) in linked_entries::<KeyEnvelope>(anchor, LinkTypes::SpaceKeyEnvelopes)? {
            if envelope.recipient == me && envelope.space_hash == space_hash && envelope.space_id == space.id && envelope.epoch == space.epoch {
                let ref_name = space_key_ref(&envelope.space_hash, &envelope.space_id, envelope.epoch);
                if x_salsa20_poly1305_shared_secret_ingest(envelope.recipient_x25519, envelope.sender_x25519, envelope.encrypted_key, Some(ref_name)).is_ok() { count += 1; }
            }
        }
    }
    Ok(count)
}

#[hdk_extern]
pub fn upload_file(input: UploadInput) -> ExternResult<ActionHash> {
    let valid_id = !input.id.is_empty() && input.id.len() <= 96 && input.id.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_');
    let valid_name = !input.name.trim().is_empty() && input.name.chars().count() <= 180
        && input.name.chars().all(|character| !character.is_control() && character != '/' && character != '\\');
    let valid_mime = !input.mime_type.is_empty() && input.mime_type.len() <= 127 && input.mime_type.contains('/')
        && input.mime_type.matches('/').count() == 1 && !input.mime_type.starts_with('/') && !input.mime_type.ends_with('/')
        && input.mime_type.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'/' | b'.' | b'+' | b'-'));
    let valid_hash = input.content_hash.len() == 71 && input.content_hash.starts_with("sha256:")
        && input.content_hash[7..].bytes().all(|byte| byte.is_ascii_hexdigit());
    if input.bytes.is_empty() { return Err(wasm_error!(WasmErrorInner::Guest("Empty files are not supported".into()))); }
    if input.bytes.len() > MAX_FILE_BYTES { return Err(wasm_error!(WasmErrorInner::Guest("Kinspace currently limits a file to 10 MiB".into()))); }
    if !valid_id || !valid_name || !valid_mime || !valid_hash {
        return Err(wasm_error!(WasmErrorInner::Guest("Invalid file metadata".into())));
    }
    let actual_hash = format!("sha256:{:x}", Sha256::digest(&input.bytes));
    if !actual_hash.eq_ignore_ascii_case(&input.content_hash) {
        return Err(wasm_error!(WasmErrorInner::Guest("Content hash does not match the uploaded bytes".into())));
    }
    let space_record = get(input.space_hash.clone(), GetOptions::default())?.ok_or(wasm_error!(WasmErrorInner::Guest("Space not found".into())))?;
    let space = space_record.entry().to_app_option::<Space>().map_err(|error| wasm_error!(error))?.ok_or(wasm_error!(WasmErrorInner::Guest("Invalid space record".into())))?;
    if space.id != input.space_id || space.epoch != input.epoch {
        return Err(wasm_error!(WasmErrorInner::Guest("Space epoch is no longer current".into())));
    }
    let proof = get(input.membership_hash.clone(), GetOptions::default())?.ok_or(wasm_error!(WasmErrorInner::Guest("Membership proof not found".into())))?;
    let me = agent_info()?.agent_initial_pubkey;
    let is_owner = if input.membership_hash == input.space_hash {
        let owner_proof = proof.entry().to_app_option::<Space>().map_err(|error| wasm_error!(error))?
            .ok_or(wasm_error!(WasmErrorInner::Guest("Owner proof is not a space record".into())))?;
        proof.action().author() == &me && owner_proof.owner == me && space.owner == me
    } else { false };
    let is_member = if input.membership_hash != input.space_hash {
        let membership = proof.entry().to_app_option::<Membership>().map_err(|error| wasm_error!(error))?
            .ok_or(wasm_error!(WasmErrorInner::Guest("Upload proof is not a membership record".into())))?;
        proof.action().author() == &me && membership.member == me && membership.space_hash == input.space_hash
            && membership.space_id == input.space_id && membership.epoch == input.epoch
    } else { false };
    if !is_owner && !is_member {
        return Err(wasm_error!(WasmErrorInner::Guest("Only a current space member can upload".into())));
    }
    let key_ref = space_key_ref(&input.space_hash, &input.space_id, input.epoch);
    let chunks: Vec<&[u8]> = input.bytes.chunks(CHUNK_BYTES).collect();
    if chunks.is_empty() || chunks.len() > MAX_CHUNK_COUNT {
        return Err(wasm_error!(WasmErrorInner::Guest("Invalid encrypted chunk count".into())));
    }
    let mut chunk_hashes = Vec::with_capacity(chunks.len());
    for (index, bytes) in chunks.iter().enumerate() {
        let cipher = x_salsa20_poly1305_encrypt(key_ref.clone(), XSalsa20Poly1305Data::from(bytes.to_vec()))?;
        let chunk = EncryptedChunk { file_id: input.id.clone(), space_hash: input.space_hash.clone(), space_id: input.space_id.clone(), epoch: input.epoch, membership_hash: input.membership_hash.clone(), index: index as u32, ciphertext: cipher };
        let hash = create_entry(EntryTypes::EncryptedChunk(chunk))?;
        chunk_hashes.push(hash);
    }
    let manifest = FileManifest { id: input.id.clone(), space_hash: input.space_hash, space_id: input.space_id.clone(), epoch: input.epoch, membership_hash: input.membership_hash, name: input.name, mime_type: input.mime_type, size: input.bytes.len() as u64, chunk_count: chunk_hashes.len() as u32, chunk_hashes, content_hash: actual_hash, owner: agent_info()?.agent_initial_pubkey, created_at: sys_time()? };
    let manifest_hash = create_entry(EntryTypes::FileManifest(manifest))?;
    link_record(Path::from(format!("kinspace.files.{}.{}", input.space_id, input.epoch)).path_entry_hash()?, manifest_hash.clone(), LinkTypes::SpaceFiles)?;
    Ok(manifest_hash)
}

#[hdk_extern]
pub fn list_files(_: ()) -> ExternResult<Vec<PublishedFile>> {
    let mut all = Vec::new();
    for (space_hash, space) in list_spaces(())? {
        let anchor = Path::from(format!("kinspace.files.{}.{}", space.id, space.epoch)).path_entry_hash()?;
        for (action_hash, manifest) in linked_entries::<FileManifest>(anchor, LinkTypes::SpaceFiles)? {
            if manifest.space_hash == space_hash && manifest.space_id == space.id && manifest.epoch == space.epoch {
                all.push(PublishedFile { action_hash, manifest });
            }
        }
    }
    Ok(all)
}

#[hdk_extern]
pub fn download_file(input: DownloadInput) -> ExternResult<Vec<u8>> {
    let manifest_action = input.manifest_hash;
    let manifest_record = get(manifest_action.clone(), GetOptions::default())?.ok_or(wasm_error!(WasmErrorInner::Guest("File manifest not found".into())))?;
    let manifest = manifest_record.entry().to_app_option::<FileManifest>().map_err(|error| wasm_error!(error))?.ok_or(wasm_error!(WasmErrorInner::Guest("Invalid manifest".into())))?;
    if manifest.size == 0 || manifest.size > MAX_FILE_BYTES as u64 || manifest.chunk_count == 0
        || manifest.chunk_count as usize > MAX_CHUNK_COUNT
        || manifest.chunk_count as usize != manifest.chunk_hashes.len() {
        return Err(wasm_error!(WasmErrorInner::Guest("File manifest exceeds supported size or chunk limits".into())));
    }
    let mut chunks: Vec<(u32, XSalsa20Poly1305EncryptedData)> = Vec::new();
    for chunk_hash in manifest.chunk_hashes.iter() {
        let record = get(chunk_hash.clone(), GetOptions::default())?.ok_or(wasm_error!(WasmErrorInner::Guest("An encrypted chunk is not available from the DHT".into())))?;
        let chunk = record.entry().to_app_option::<EncryptedChunk>().map_err(|error| wasm_error!(error))?.ok_or(wasm_error!(WasmErrorInner::Guest("Manifest points to a non-chunk record".into())))?;
        if chunk.file_id != manifest.id || chunk.space_hash != manifest.space_hash || chunk.space_id != manifest.space_id
            || chunk.epoch != manifest.epoch || chunk.membership_hash != manifest.membership_hash
            || chunk.index >= manifest.chunk_count || record.action().author() != manifest_record.action().author() {
            return Err(wasm_error!(WasmErrorInner::Guest("Chunk does not belong to this manifest".into())));
        }
        chunks.push((chunk.index, chunk.ciphertext));
    }
    chunks.sort_by_key(|item| item.0);
    if chunks.len() != manifest.chunk_count as usize { return Err(wasm_error!(WasmErrorInner::Guest("Some encrypted chunks are unavailable from the DHT".into()))); }
    let key_ref = space_key_ref(&manifest.space_hash, &manifest.space_id, manifest.epoch);
    let mut output = Vec::with_capacity(manifest.size as usize);
    for (expected_index, (index, cipher)) in chunks.into_iter().enumerate() {
        if index as usize != expected_index { return Err(wasm_error!(WasmErrorInner::Guest("Encrypted chunk indexes are incomplete or duplicated".into()))); }
        if let Some(plain) = x_salsa20_poly1305_decrypt(key_ref.clone(), cipher)? {
            output.extend_from_slice(plain.as_ref());
        } else { return Err(wasm_error!(WasmErrorInner::Guest(format!("Could not decrypt chunk {}", index)))); }
    }
    if output.len() as u64 != manifest.size { return Err(wasm_error!(WasmErrorInner::Guest("Decrypted size does not match the manifest".into()))); }
    let actual_hash = format!("sha256:{:x}", Sha256::digest(&output));
    if !actual_hash.eq_ignore_ascii_case(&manifest.content_hash) {
        return Err(wasm_error!(WasmErrorInner::Guest("Decrypted file failed its SHA-256 integrity check".into())));
    }
    Ok(output)
}
