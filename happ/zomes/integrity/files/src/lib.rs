use hdi::prelude::*;

const MAX_NAME: usize = 180;
const MAX_ID: usize = 96;
const MAX_CHUNK_BYTES: usize = 256 * 1024 + 128;
const CHUNK_BYTES: u64 = 256 * 1024;
const MAX_FILE_BYTES: u64 = 10 * 1024 * 1024;
const MAX_CHUNK_COUNT: u32 = 40;

#[hdk_entry_helper]
#[derive(Clone, PartialEq)]
pub struct Space {
    pub id: String,
    pub name: String,
    pub owner: AgentPubKey,
    pub epoch: u32,
    pub previous_hash: Option<ActionHash>,
    pub created_at: Timestamp,
}

#[hdk_entry_helper]
#[derive(Clone, PartialEq)]
pub struct Invite {
    pub space_hash: ActionHash,
    pub space_id: String,
    pub invitee: AgentPubKey,
    pub epoch: u32,
    pub created_at: Timestamp,
}

#[hdk_entry_helper]
#[derive(Clone, PartialEq)]
pub struct Membership {
    pub space_hash: ActionHash,
    pub space_id: String,
    pub owner: AgentPubKey,
    pub invite_hash: ActionHash,
    pub member: AgentPubKey,
    pub epoch: u32,
    pub accepted_at: Timestamp,
}

#[hdk_entry_helper]
#[derive(Clone, PartialEq)]
pub struct AgentEncryptionKey {
    pub agent: AgentPubKey,
    pub key: X25519PubKey,
    pub created_at: Timestamp,
}

#[hdk_entry_helper]
#[derive(Clone, PartialEq)]
pub struct KeyEnvelope {
    pub space_hash: ActionHash,
    pub space_id: String,
    pub epoch: u32,
    pub sender_membership: ActionHash,
    pub recipient_membership: ActionHash,
    pub sender_key_hash: ActionHash,
    pub recipient_key_hash: ActionHash,
    pub recipient: AgentPubKey,
    pub sender_x25519: X25519PubKey,
    pub recipient_x25519: X25519PubKey,
    pub encrypted_key: XSalsa20Poly1305EncryptedData,
}

#[hdk_entry_helper]
#[derive(Clone, PartialEq)]
pub struct FileManifest {
    pub id: String,
    pub space_hash: ActionHash,
    pub space_id: String,
    pub epoch: u32,
    pub membership_hash: ActionHash,
    pub name: String,
    pub mime_type: String,
    pub size: u64,
    pub chunk_count: u32,
    pub chunk_hashes: Vec<ActionHash>,
    pub content_hash: String,
    pub owner: AgentPubKey,
    pub created_at: Timestamp,
}

#[hdk_entry_helper]
#[derive(Clone, PartialEq)]
pub struct EncryptedChunk {
    pub file_id: String,
    pub space_hash: ActionHash,
    pub space_id: String,
    pub epoch: u32,
    pub membership_hash: ActionHash,
    pub index: u32,
    pub ciphertext: XSalsa20Poly1305EncryptedData,
}

#[hdk_entry_types]
#[unit_enum(UnitEntryTypes)]
pub enum EntryTypes {
    Space(Space),
    Invite(Invite),
    Membership(Membership),
    AgentEncryptionKey(AgentEncryptionKey),
    KeyEnvelope(KeyEnvelope),
    FileManifest(FileManifest),
    EncryptedChunk(EncryptedChunk),
}

#[hdk_link_types]
pub enum LinkTypes {
    Spaces,
    SpaceInvites,
    SpaceMembers,
    AgentKeys,
    SpaceKeyEnvelopes,
    SpaceFiles,
    FileChunks,
}

#[hdk_extern]
pub fn validate(op: Op) -> ExternResult<ValidateCallbackResult> {
    match op.flattened::<EntryTypes, LinkTypes>()? {
        FlatOp::CreateEntry(OpEntry::CreateEntry { app_entry, action }) => {
            let author = action.author().clone();
            match app_entry {
                EntryTypes::Space(value) => valid_space(&value, &author),
                EntryTypes::Invite(value) => validate_invite(&value, &author),
                EntryTypes::Membership(value) => validate_membership(&value, &author),
                EntryTypes::AgentEncryptionKey(value) => valid_result(value.agent == author, "Encryption key must belong to its author"),
                EntryTypes::KeyEnvelope(value) => validate_key_envelope(&value, &author),
                EntryTypes::FileManifest(value) => validate_manifest(&value, &author),
                EntryTypes::EncryptedChunk(value) => validate_chunk(&value, &author),
            }
        }
        FlatOp::Update(_) | FlatOp::Delete(_) => Ok(ValidateCallbackResult::Invalid(
            "Kinspace records are immutable; create a new record instead".into(),
        )),
        FlatOp::Link(OpLink::CreateLink { link_type, action }) => {
            validate_link(link_type, &action, action.author())
        }
        FlatOp::Link(OpLink::DeleteLink { .. }) => Ok(ValidateCallbackResult::Invalid(
            "Kinspace index links cannot be deleted".into(),
        )),
        _ => Ok(ValidateCallbackResult::Valid),
    }
}

fn validate_link(link_type: LinkTypes, action: &TypedAction<CreateLinkData>, author: &AgentPubKey) -> ExternResult<ValidateCallbackResult> {
    let Some(target_hash) = action.target_address.clone().into_action_hash() else {
        return Ok(ValidateCallbackResult::Invalid("Kinspace links must target an action record".into()));
    };
    let target_record = must_get_valid_record(target_hash)?;
    let base_hash = action.base_address.clone().into_entry_hash();
    let valid_base = |anchor: ExternResult<EntryHash>| -> ExternResult<bool> {
        Ok(base_hash == Some(anchor?))
    };

    match link_type {
        LinkTypes::Spaces => {
            let Some(space) = target_record.entry().to_app_option::<Space>().map_err(|error| wasm_error!(error))? else {
                return Ok(ValidateCallbackResult::Invalid("Spaces links must target space records".into()));
            };
            valid_result(target_record.action().author() == author && space.owner == *author
                && space.epoch > 0 && valid_id(&space.id) && valid_name(&space.name)
                && valid_space_parent(&space, author)?
                && valid_base(Path::from("kinspace.spaces").path_entry_hash())?,
                "Only a space owner may index their own space")
        }
        LinkTypes::SpaceInvites => {
            let Some(invite) = target_record.entry().to_app_option::<Invite>().map_err(|error| wasm_error!(error))? else {
                return Ok(ValidateCallbackResult::Invalid("Invite links must target invitation records".into()));
            };
            let anchor = Path::from(format!("kinspace.invites.{}.{}", invite.space_id, invite.epoch)).path_entry_hash()?;
            let space_record = must_get_valid_record(invite.space_hash.clone())?;
            let Some(space) = space_record.entry().to_app_option::<Space>().map_err(|error| wasm_error!(error))? else {
                return Ok(ValidateCallbackResult::Invalid("Invite must reference a space".into()));
            };
            valid_result(target_record.action().author() == author && space.owner == *author
                && space.id == invite.space_id && space.epoch == invite.epoch && valid_base(Ok(anchor))?,
                "Invitation links must be authored by the invitation owner at the matching index")
        }
        LinkTypes::SpaceMembers => {
            let Some(member) = target_record.entry().to_app_option::<Membership>().map_err(|error| wasm_error!(error))? else {
                return Ok(ValidateCallbackResult::Invalid("Member links must target membership records".into()));
            };
            let anchor = Path::from(format!("kinspace.members.{}.{}", member.space_id, member.epoch)).path_entry_hash()?;
            let invite_record = must_get_valid_record(member.invite_hash.clone())?;
            let Some(invite) = invite_record.entry().to_app_option::<Invite>().map_err(|error| wasm_error!(error))? else {
                return Ok(ValidateCallbackResult::Invalid("Membership must reference an invite".into()));
            };
            valid_result(target_record.action().author() == author && member.member == *author
                && invite_record.action().author() == &member.owner && invite.invitee == member.member
                && invite.space_hash == member.space_hash && invite.space_id == member.space_id && invite.epoch == member.epoch
                && valid_base(Ok(anchor))?,
                "Membership links must be authored by the accepting member at the matching index")
        }
        LinkTypes::AgentKeys => {
            let Some(key) = target_record.entry().to_app_option::<AgentEncryptionKey>().map_err(|error| wasm_error!(error))? else {
                return Ok(ValidateCallbackResult::Invalid("Agent-key links must target encryption-key records".into()));
            };
            let anchor = Path::from(format!("kinspace.agent_keys.{}", key.agent)).path_entry_hash()?;
            valid_result(target_record.action().author() == author && key.agent == *author && valid_base(Ok(anchor))?,
                "Agents may only index their own encryption keys")
        }
        LinkTypes::SpaceKeyEnvelopes => {
            let Some(envelope) = target_record.entry().to_app_option::<KeyEnvelope>().map_err(|error| wasm_error!(error))? else {
                return Ok(ValidateCallbackResult::Invalid("Key-envelope links must target envelope records".into()));
            };
            let anchor = Path::from(format!("kinspace.keys.{}.{}", envelope.space_id, envelope.epoch)).path_entry_hash()?;
            if target_record.action().author() != author {
                return valid_result(false, "Key-envelope links must be authored by the sender");
            }
            if !valid_link_member_proof(&envelope.sender_membership, &envelope.space_hash, &envelope.space_id, envelope.epoch, author)?
                || !valid_link_member_proof(&envelope.recipient_membership, &envelope.space_hash, &envelope.space_id, envelope.epoch, &envelope.recipient)? {
                return valid_result(false, "Key envelope must reference valid sender and recipient memberships");
            }
            valid_result(valid_base(Ok(anchor))?,
                "Key-envelope links must be authored by the sender at the matching index")
        }
        LinkTypes::SpaceFiles => {
            let Some(manifest) = target_record.entry().to_app_option::<FileManifest>().map_err(|error| wasm_error!(error))? else {
                return Ok(ValidateCallbackResult::Invalid("File links must target file manifests".into()));
            };
            let anchor = Path::from(format!("kinspace.files.{}.{}", manifest.space_id, manifest.epoch)).path_entry_hash()?;
            if target_record.action().author() != author || manifest.owner != *author
                || !valid_link_member_proof(&manifest.membership_hash, &manifest.space_hash, &manifest.space_id, manifest.epoch, author)? {
                return valid_result(false, "File links must be authored by a member for the matching space epoch");
            }
            valid_result(valid_base(Ok(anchor))?,
                "File links must be authored by the manifest owner at the matching index")
        }
        LinkTypes::FileChunks => Ok(ValidateCallbackResult::Invalid(
            "Chunks are indexed by their file manifest".into(),
        )),
    }
}

fn valid_space_parent(space: &Space, author: &AgentPubKey) -> ExternResult<bool> {
    match space.previous_hash.as_ref() {
        None => Ok(space.epoch == 1),
        Some(previous_hash) => {
            let record = must_get_valid_record(previous_hash.clone())?;
            let Some(previous) = record.entry().to_app_option::<Space>().map_err(|error| wasm_error!(error))? else { return Ok(false); };
            Ok(record.action().author() == author && previous.owner == *author && previous.id == space.id
                && previous.epoch.checked_add(1) == Some(space.epoch))
        }
    }
}

fn valid_link_member_proof(proof_hash: &ActionHash, space_hash: &ActionHash, space_id: &str, epoch: u32, agent: &AgentPubKey) -> ExternResult<bool> {
    let record = must_get_valid_record(proof_hash.clone())?;
    if proof_hash == space_hash {
        let Some(space) = record.entry().to_app_option::<Space>().map_err(|error| wasm_error!(error))? else { return Ok(false); };
        return Ok(record.action().author() == agent && space.owner == *agent && proof_hash == space_hash && space.id == space_id && space.epoch == epoch);
    }
    let Some(member) = record.entry().to_app_option::<Membership>().map_err(|error| wasm_error!(error))? else { return Ok(false); };
    let invite_record = must_get_valid_record(member.invite_hash.clone())?;
    let Some(invite) = invite_record.entry().to_app_option::<Invite>().map_err(|error| wasm_error!(error))? else { return Ok(false); };
    Ok(record.action().author() == agent && member.member == *agent && member.space_hash == *space_hash
        && member.space_id == space_id && member.epoch == epoch && invite_record.action().author() == &member.owner
        && invite.invitee == *agent && invite.space_hash == *space_hash && invite.space_id == space_id && invite.epoch == epoch)
}

fn validate_invite(invite: &Invite, author: &AgentPubKey) -> ExternResult<ValidateCallbackResult> {
    if !valid_id(&invite.space_id) || invite.invitee == *author {
        return Ok(ValidateCallbackResult::Invalid("Invalid invite fields".into()));
    }
    let record = must_get_valid_record(invite.space_hash.clone())?;
    let Some(space) = record.entry().to_app_option::<Space>().map_err(|error| wasm_error!(error))? else {
        return Ok(ValidateCallbackResult::Invalid("Invite must reference a space".into()));
    };
    valid_result(space.owner == *author && space.id == invite.space_id && space.epoch == invite.epoch,
        "Only the space owner may invite members to the matching space epoch")
}

fn valid_space(space: &Space, author: &AgentPubKey) -> ExternResult<ValidateCallbackResult> {
    if space.owner != *author || !valid_id(&space.id) || !valid_name(&space.name) || space.epoch == 0 {
        return Ok(ValidateCallbackResult::Invalid("Space must have a valid ID and name and be authored by its owner".into()));
    }
    match space.previous_hash.as_ref() {
        None => valid_result(space.epoch == 1, "A root space must start at epoch 1"),
        Some(previous_hash) => {
            let record = must_get_valid_record(previous_hash.clone())?;
            let Some(previous) = record.entry().to_app_option::<Space>().map_err(|error| wasm_error!(error))? else {
                return Ok(ValidateCallbackResult::Invalid("Rotated space must reference a previous space epoch".into()));
            };
            valid_result(previous.owner == *author && previous.id == space.id && previous.epoch.checked_add(1) == Some(space.epoch),
                "Only the same owner can create the next sequential space epoch")
        }
    }
}

fn validate_membership(member: &Membership, author: &AgentPubKey) -> ExternResult<ValidateCallbackResult> {
    if member.member != *author || !valid_id(&member.space_id) {
        return Ok(ValidateCallbackResult::Invalid("Membership must be accepted by its member".into()));
    }
    let invite_record = must_get_valid_record(member.invite_hash.clone())?;
    let Some(invite) = invite_record.entry().to_app_option::<Invite>().map_err(|error| wasm_error!(error))? else {
        return Ok(ValidateCallbackResult::Invalid("Membership must reference an invite".into()));
    };
    valid_result(invite.invitee == *author && invite.space_hash == member.space_hash && invite.space_id == member.space_id
        && invite.epoch == member.epoch && invite_record.action().author() == &member.owner,
        "Membership does not match an owner-authored invitation")
}

fn validate_key_envelope(envelope: &KeyEnvelope, author: &AgentPubKey) -> ExternResult<ValidateCallbackResult> {
    if !valid_id(&envelope.space_id) || envelope.recipient == *author {
        return Ok(ValidateCallbackResult::Invalid("Invalid key envelope".into()));
    }
    let sender_ok = member_proof(&envelope.sender_membership, &envelope.space_hash, &envelope.space_id, envelope.epoch, author)?;
    if !sender_ok { return Ok(ValidateCallbackResult::Invalid("Key sender is not a member of this space epoch".into())); }
    let recipient_record = must_get_valid_record(envelope.recipient_membership.clone())?;
    let Some(member) = recipient_record.entry().to_app_option::<Membership>().map_err(|error| wasm_error!(error))? else {
        return Ok(ValidateCallbackResult::Invalid("Key recipient must have accepted an invite".into()));
    };
    if member.member != envelope.recipient || member.space_hash != envelope.space_hash || member.space_id != envelope.space_id || member.epoch != envelope.epoch {
        return Ok(ValidateCallbackResult::Invalid("Key recipient is not an accepted member of this space epoch".into()));
    }
    let sender_key_record = must_get_valid_record(envelope.sender_key_hash.clone())?;
    let Some(sender_key) = sender_key_record.entry().to_app_option::<AgentEncryptionKey>().map_err(|error| wasm_error!(error))? else {
        return Ok(ValidateCallbackResult::Invalid("Key envelope must reference the sender's published encryption key".into()));
    };
    let recipient_key_record = must_get_valid_record(envelope.recipient_key_hash.clone())?;
    let Some(recipient_key) = recipient_key_record.entry().to_app_option::<AgentEncryptionKey>().map_err(|error| wasm_error!(error))? else {
        return Ok(ValidateCallbackResult::Invalid("Key envelope must reference the recipient's published encryption key".into()));
    };
    valid_result(sender_key_record.action().author() == author && sender_key.agent == *author && sender_key.key == envelope.sender_x25519
        && recipient_key_record.action().author() == &envelope.recipient && recipient_key.agent == envelope.recipient && recipient_key.key == envelope.recipient_x25519,
        "Key envelope public keys must match the agents' signed key records")
}

fn validate_manifest(manifest: &FileManifest, author: &AgentPubKey) -> ExternResult<ValidateCallbackResult> {
    let expected_chunks = manifest.size.saturating_add(CHUNK_BYTES - 1) / CHUNK_BYTES;
    let valid_fields = valid_id(&manifest.id) && valid_id(&manifest.space_id) && valid_name(&manifest.name)
        && manifest.size > 0 && manifest.size <= MAX_FILE_BYTES
        && manifest.chunk_count as u64 == expected_chunks && manifest.chunk_count as usize == manifest.chunk_hashes.len()
        && manifest.chunk_count <= MAX_CHUNK_COUNT && valid_mime_type(&manifest.mime_type)
        && valid_sha256(&manifest.content_hash) && manifest.owner == *author;
    if !valid_fields { return Ok(ValidateCallbackResult::Invalid("Invalid file manifest fields".into())); }
    let space_record = must_get_valid_record(manifest.space_hash.clone())?;
    let Some(space) = space_record.entry().to_app_option::<Space>().map_err(|error| wasm_error!(error))? else {
        return Ok(ValidateCallbackResult::Invalid("Manifest must reference a space".into()));
    };
    if space.id != manifest.space_id || space.epoch != manifest.epoch {
        return Ok(ValidateCallbackResult::Invalid("Manifest space or epoch does not match".into()));
    }
    if !member_proof(&manifest.membership_hash, &manifest.space_hash, &manifest.space_id, manifest.epoch, author)? {
        return Ok(ValidateCallbackResult::Invalid("File author is not a member of this space epoch".into()));
    }
    for (index, chunk_hash) in manifest.chunk_hashes.iter().enumerate() {
        let chunk_record = must_get_valid_record(chunk_hash.clone())?;
        let Some(chunk) = chunk_record.entry().to_app_option::<EncryptedChunk>().map_err(|error| wasm_error!(error))? else {
            return Ok(ValidateCallbackResult::Invalid("Manifest references a non-chunk record".into()));
        };
        let chunk_is_valid = chunk_record.action().author() == author && chunk.file_id == manifest.id
            && chunk.space_hash == manifest.space_hash && chunk.space_id == manifest.space_id
            && chunk.epoch == manifest.epoch && chunk.membership_hash == manifest.membership_hash
            && chunk.index as usize == index;
        if !chunk_is_valid { return Ok(ValidateCallbackResult::Invalid("Manifest chunk list does not match its encrypted chunks".into())); }
    }
    Ok(ValidateCallbackResult::Valid)
}

fn validate_chunk(chunk: &EncryptedChunk, author: &AgentPubKey) -> ExternResult<ValidateCallbackResult> {
    let cipher_bytes = chunk.ciphertext.as_encrypted_data_ref().len();
    if !valid_id(&chunk.file_id) || !valid_id(&chunk.space_id) || chunk.index >= MAX_CHUNK_COUNT
        || cipher_bytes < 16 || cipher_bytes > MAX_CHUNK_BYTES {
        return Ok(ValidateCallbackResult::Invalid("Invalid encrypted chunk fields".into()));
    }
    let space_record = must_get_valid_record(chunk.space_hash.clone())?;
    let Some(space) = space_record.entry().to_app_option::<Space>().map_err(|error| wasm_error!(error))? else {
        return Ok(ValidateCallbackResult::Invalid("Chunk must reference a space".into()));
    };
    if space.id != chunk.space_id || space.epoch != chunk.epoch {
        return Ok(ValidateCallbackResult::Invalid("Chunk space or epoch does not match".into()));
    }
    if !member_proof(&chunk.membership_hash, &chunk.space_hash, &chunk.space_id, chunk.epoch, author)? {
        return Ok(ValidateCallbackResult::Invalid("Chunk author is not a member of this space epoch".into()));
    }
    Ok(ValidateCallbackResult::Valid)
}

fn member_proof(proof_hash: &ActionHash, space_hash: &ActionHash, space_id: &str, epoch: u32, agent: &AgentPubKey) -> ExternResult<bool> {
    let record = must_get_valid_record(proof_hash.clone())?;
    if proof_hash == space_hash {
        let Some(space) = record.entry().to_app_option::<Space>().map_err(|error| wasm_error!(error))? else { return Ok(false); };
        return Ok(record.action().author() == agent && space.owner == *agent && proof_hash == space_hash && space.id == space_id && space.epoch == epoch);
    }
    let Some(member) = record.entry().to_app_option::<Membership>().map_err(|error| wasm_error!(error))? else { return Ok(false); };
    if record.action().author() != agent { return Ok(false); }
    let invite_record = must_get_valid_record(member.invite_hash.clone())?;
    let Some(invite) = invite_record.entry().to_app_option::<Invite>().map_err(|error| wasm_error!(error))? else { return Ok(false); };
    Ok(member.member == *agent && member.space_hash == *space_hash && member.space_id == space_id && member.epoch == epoch
        && invite_record.action().author() == &member.owner && invite.invitee == *agent && invite.space_hash == *space_hash
        && invite.space_id == space_id && invite.epoch == epoch)
}

fn valid_result(condition: bool, message: &str) -> ExternResult<ValidateCallbackResult> {
    if condition { Ok(ValidateCallbackResult::Valid) }
    else { Ok(ValidateCallbackResult::Invalid(message.into())) }
}
fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= MAX_ID && id.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}
fn valid_name(name: &str) -> bool {
    !name.trim().is_empty() && name.chars().count() <= MAX_NAME
        && name.chars().all(|character| !character.is_control() && character != '/' && character != '\\')
}
fn valid_mime_type(value: &str) -> bool {
    !value.is_empty() && value.len() <= 127 && value.bytes().all(|byte| {
        byte.is_ascii_alphanumeric() || matches!(byte, b'/' | b'.' | b'+' | b'-')
    }) && value.matches('/').count() == 1 && !value.starts_with('/') && !value.ends_with('/')
}
fn valid_sha256(hash: &str) -> bool {
    hash.len() == 71 && hash.starts_with("sha256:") && hash[7..].bytes().all(|byte| byte.is_ascii_hexdigit())
}
