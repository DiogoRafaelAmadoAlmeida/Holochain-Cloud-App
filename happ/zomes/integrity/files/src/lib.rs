use hdi::prelude::*;

const MAX_FILE_NAME_CHARS: usize = 180;
const MAX_HASH_CHARS: usize = 80;
const MAX_SPACE_ID_CHARS: usize = 96;

#[hdk_entry_helper]
#[derive(Clone, PartialEq)]
pub struct FileMetadata {
    pub name: String,
    pub mime_type: String,
    pub size: u64,
    pub content_hash: String,
    pub space_id: Option<String>,
    pub owner: AgentPubKey,
    pub created_at: Timestamp,
}

#[hdk_entry_types]
#[unit_enum(UnitEntryTypes)]
pub enum EntryTypes { FileMetadata(FileMetadata) }

#[hdk_link_types]
pub enum LinkTypes { AllFiles }

#[hdk_extern]
pub fn validate(op: Op) -> ExternResult<ValidateCallbackResult> {
    match op.flattened()? {
        FlatOp::StoreEntry(OpEntry::CreateEntry { app_entry, action }) => match app_entry {
            EntryTypes::FileMetadata(metadata) => {
                let valid = validate_metadata(&metadata);
                if metadata.owner != action.data.author {
                    Ok(ValidateCallbackResult::Invalid("File metadata owner must match the source-chain author".into()))
                } else { Ok(valid) }
            }
        },
        _ => Ok(ValidateCallbackResult::Valid),
    }
}

fn validate_metadata(metadata: &FileMetadata) -> ValidateCallbackResult {
    let valid_name = !metadata.name.trim().is_empty() && metadata.name.chars().count() <= MAX_FILE_NAME_CHARS;
    let valid_hash = metadata.content_hash.starts_with("sha256:") && metadata.content_hash.len() <= MAX_HASH_CHARS;
    let valid_space = metadata.space_id.as_ref().map_or(true, |id| !id.trim().is_empty() && id.chars().count() <= MAX_SPACE_ID_CHARS);
    if valid_name && valid_hash && valid_space { ValidateCallbackResult::Valid }
    else { ValidateCallbackResult::Invalid("Invalid Kinspace file metadata".into()) }
}
