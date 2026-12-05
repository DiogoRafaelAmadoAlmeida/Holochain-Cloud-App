use hdk::prelude::*;
use kinspace_integrity::{EntryTypes, FileMetadata, LinkTypes};

#[derive(Serialize, Deserialize, Debug)]
pub struct PublishFileInput {
    pub name: String,
    pub mime_type: String,
    pub size: u64,
    pub content_hash: String,
    pub space_id: Option<String>,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct PublishedFile {
    pub action_hash: ActionHash,
    pub metadata: FileMetadata,
}

#[hdk_extern]
pub fn publish_file(input: PublishFileInput) -> ExternResult<ActionHash> {
    let metadata = FileMetadata {
        name: input.name, mime_type: input.mime_type, size: input.size,
        content_hash: input.content_hash, space_id: input.space_id,
        owner: agent_info()?.agent_initial_pubkey, created_at: sys_time()?,
    };
    let action_hash = create_entry(EntryTypes::FileMetadata(metadata))?;
    let index = Path::from("kinspace.files");
    index.ensure()?;
    create_link(index.path_entry_hash()?, action_hash.clone(), LinkTypes::AllFiles, ())?;
    Ok(action_hash)
}

#[hdk_extern]
pub fn list_files(_: ()) -> ExternResult<Vec<PublishedFile>> {
    let index = Path::from("kinspace.files");
    let links = get_links(GetLinksInputBuilder::try_new(index.path_entry_hash()?, LinkTypes::AllFiles)?.build())?;
    let mut files = Vec::new();
    for link in links {
        let Some(action_hash) = link.target.into_action_hash() else { continue; };
        let Some(record) = get(action_hash.clone(), GetOptions::default())? else { continue; };
        if let Some(metadata) = record.entry().to_app_option::<FileMetadata>()? {
            files.push(PublishedFile { action_hash, metadata });
        }
    }
    Ok(files)
}
