use anyhow::Context;
use clap::Args;
use clap::Parser;
use clap::Subcommand;
use clap::ValueEnum;
use serde::Deserialize;
use serde::Serialize;
use std::fmt;
use std::fs;
use std::path::PathBuf;
use std::time::SystemTime;
use std::time::UNIX_EPOCH;

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, ValueEnum)]
#[serde(rename_all = "snake_case")]
pub enum DocumentType {
    /// บิลเงินสด
    CashBill,
    /// เอกสารการร่วมลงทะเบียน
    CoRegistration,
    /// เอกสารที่ต้องใช้ระหว่างงาน
    EventRequired,
    /// เอกสารบันทึกการประชุม
    MeetingMinutes,
    /// เอกสาร Report
    Report,
}

impl DocumentType {
    pub const ALL: [DocumentType; 5] = [
        DocumentType::CashBill,
        DocumentType::CoRegistration,
        DocumentType::EventRequired,
        DocumentType::MeetingMinutes,
        DocumentType::Report,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            DocumentType::CashBill => "บิลเงินสด",
            DocumentType::CoRegistration => "เอกสารการร่วมลงทะเบียน",
            DocumentType::EventRequired => "เอกสารที่ต้องใช้ระหว่างงาน",
            DocumentType::MeetingMinutes => "เอกสารบันทึกการประชุม",
            DocumentType::Report => "เอกสาร Report",
        }
    }
}

impl fmt::Display for DocumentType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            DocumentType::CashBill => "cash-bill",
            DocumentType::CoRegistration => "co-registration",
            DocumentType::EventRequired => "event-required",
            DocumentType::MeetingMinutes => "meeting-minutes",
            DocumentType::Report => "report",
        })
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[derive(Default)]
pub enum DocumentStatus {
    Draft,
    #[default]
    Attached,
    Archived,
}

impl fmt::Display for DocumentStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            DocumentStatus::Draft => "draft",
            DocumentStatus::Attached => "attached",
            DocumentStatus::Archived => "archived",
        })
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct TaskDocument {
    pub id: String,
    pub task_id: Option<String>,
    pub event_id: Option<String>,
    pub document_type: DocumentType,
    pub title: String,
    pub file_path: Option<PathBuf>,
    pub attachment_id: Option<String>,
    pub status: DocumentStatus,
    pub created_at: u64,
    pub updated_at: u64,
}

#[derive(Clone, Debug, Default)]
pub struct CreateDocumentParams {
    pub task_id: Option<String>,
    pub event_id: Option<String>,
    pub document_type: Option<DocumentType>,
    pub title: String,
    pub file_path: Option<PathBuf>,
    pub attachment_id: Option<String>,
    pub status: Option<DocumentStatus>,
}

#[derive(Clone, Debug, Default)]
pub struct UpdateDocumentParams {
    pub document_type: Option<DocumentType>,
    pub title: Option<String>,
    pub file_path: Option<PathBuf>,
    pub attachment_id: Option<String>,
    pub status: Option<DocumentStatus>,
}

#[derive(Clone, Debug, Default)]
pub struct DocumentFilter {
    pub task_id: Option<String>,
    pub event_id: Option<String>,
    pub document_type: Option<DocumentType>,
}

#[derive(Clone, Debug)]
pub struct TaskDocumentService {
    storage_path: PathBuf,
}

impl TaskDocumentService {
    pub fn new(storage_path: PathBuf) -> Self {
        Self { storage_path }
    }

    pub fn create(&self, params: CreateDocumentParams) -> anyhow::Result<TaskDocument> {
        let document_type = params
            .document_type
            .context("document_type is required before saving a task document")?;
        validate_title(&params.title)?;
        validate_attachment(&params.file_path, &params.attachment_id)?;

        let mut documents = self.load()?;
        let now = now_epoch_seconds();
        let document = TaskDocument {
            id: next_document_id(documents.len()),
            task_id: params.task_id,
            event_id: params.event_id,
            document_type,
            title: params.title,
            file_path: params.file_path,
            attachment_id: params.attachment_id,
            status: params.status.unwrap_or_default(),
            created_at: now,
            updated_at: now,
        };
        documents.push(document.clone());
        self.save(&documents)?;
        Ok(document)
    }

    pub fn update(&self, id: &str, params: UpdateDocumentParams) -> anyhow::Result<TaskDocument> {
        let mut documents = self.load()?;
        let Some(document) = documents.iter_mut().find(|document| document.id == id) else {
            anyhow::bail!("document not found: {id}");
        };

        if let Some(document_type) = params.document_type {
            document.document_type = document_type;
        }
        if let Some(title) = params.title {
            validate_title(&title)?;
            document.title = title;
        }
        if params.file_path.is_some() {
            document.file_path = params.file_path;
        }
        if params.attachment_id.is_some() {
            document.attachment_id = params.attachment_id;
        }
        if let Some(status) = params.status {
            document.status = status;
        }
        validate_attachment(&document.file_path, &document.attachment_id)?;
        document.updated_at = now_epoch_seconds();
        let updated = document.clone();
        self.save(&documents)?;
        Ok(updated)
    }

    pub fn delete(&self, id: &str) -> anyhow::Result<bool> {
        let mut documents = self.load()?;
        let original_len = documents.len();
        documents.retain(|document| document.id != id);
        let deleted = documents.len() != original_len;
        if deleted {
            self.save(&documents)?;
        }
        Ok(deleted)
    }

    pub fn find(&self, id: &str) -> anyhow::Result<Option<TaskDocument>> {
        Ok(self.load()?.into_iter().find(|document| document.id == id))
    }

    pub fn list(&self, filter: DocumentFilter) -> anyhow::Result<Vec<TaskDocument>> {
        Ok(self
            .load()?
            .into_iter()
            .filter(|document| filter.matches(document))
            .collect())
    }

    fn load(&self) -> anyhow::Result<Vec<TaskDocument>> {
        if !self.storage_path.exists() {
            return Ok(Vec::new());
        }
        let bytes = fs::read(&self.storage_path)
            .with_context(|| format!("failed to read {}", self.storage_path.display()))?;
        let documents = serde_json::from_slice(&bytes)
            .with_context(|| format!("failed to parse {}", self.storage_path.display()))?;
        Ok(documents)
    }

    fn save(&self, documents: &[TaskDocument]) -> anyhow::Result<()> {
        if let Some(parent) = self.storage_path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)
                .with_context(|| format!("failed to create {}", parent.display()))?;
        }
        let json = serde_json::to_vec_pretty(documents)?;
        fs::write(&self.storage_path, json)
            .with_context(|| format!("failed to write {}", self.storage_path.display()))?;
        Ok(())
    }
}

impl DocumentFilter {
    fn matches(&self, document: &TaskDocument) -> bool {
        if self
            .task_id
            .as_deref()
            .is_some_and(|id| document.task_id.as_deref() != Some(id))
        {
            return false;
        }
        if self
            .event_id
            .as_deref()
            .is_some_and(|id| document.event_id.as_deref() != Some(id))
        {
            return false;
        }
        if self
            .document_type
            .as_ref()
            .is_some_and(|document_type| &document.document_type != document_type)
        {
            return false;
        }
        true
    }
}

#[derive(Debug, Parser)]
pub struct DocumentsCli {
    /// JSON file used to store task documents.
    #[arg(
        long = "store",
        value_name = "PATH",
        default_value = ".codex/task-documents.json"
    )]
    store: PathBuf,

    #[command(subcommand)]
    command: DocumentsCommand,
}

#[derive(Debug, Subcommand)]
enum DocumentsCommand {
    /// Create a task or event document and attach a file reference.
    Create(CreateDocumentCli),
    /// Update document metadata.
    Update(UpdateDocumentCli),
    /// Delete a document by id.
    Delete(DeleteDocumentCli),
    /// Find documents, optionally filtered by task/event/type.
    List(ListDocumentsCli),
    /// Show one document by id.
    Show(ShowDocumentCli),
    /// Print the supported task document categories.
    Types,
}

#[derive(Debug, Args)]
struct CreateDocumentCli {
    #[arg(long = "task-id", value_name = "TASK_ID", conflicts_with = "event_id")]
    task_id: Option<String>,

    #[arg(long = "event-id", value_name = "EVENT_ID")]
    event_id: Option<String>,

    #[arg(long = "type", value_enum, value_name = "DOCUMENT_TYPE")]
    document_type: DocumentType,

    #[arg(long = "title", value_name = "TITLE")]
    title: String,

    #[arg(long = "file", value_name = "PATH", conflicts_with = "attachment_id")]
    file_path: Option<PathBuf>,

    #[arg(long = "attachment-id", value_name = "ATTACHMENT_ID")]
    attachment_id: Option<String>,
}

#[derive(Debug, Args)]
struct UpdateDocumentCli {
    #[arg(value_name = "DOCUMENT_ID")]
    id: String,

    #[arg(long = "type", value_enum, value_name = "DOCUMENT_TYPE")]
    document_type: Option<DocumentType>,

    #[arg(long = "title", value_name = "TITLE")]
    title: Option<String>,

    #[arg(long = "file", value_name = "PATH", conflicts_with = "attachment_id")]
    file_path: Option<PathBuf>,

    #[arg(long = "attachment-id", value_name = "ATTACHMENT_ID")]
    attachment_id: Option<String>,

    #[arg(long = "status", value_parser = parse_status, value_name = "STATUS")]
    status: Option<DocumentStatus>,
}

#[derive(Debug, Args)]
struct DeleteDocumentCli {
    #[arg(value_name = "DOCUMENT_ID")]
    id: String,
}

#[derive(Debug, Args)]
struct ListDocumentsCli {
    #[arg(long = "task-id", value_name = "TASK_ID")]
    task_id: Option<String>,

    #[arg(long = "event-id", value_name = "EVENT_ID")]
    event_id: Option<String>,

    #[arg(long = "type", value_enum, value_name = "DOCUMENT_TYPE")]
    document_type: Option<DocumentType>,
}

#[derive(Debug, Args)]
struct ShowDocumentCli {
    #[arg(value_name = "DOCUMENT_ID")]
    id: String,
}

pub fn run_documents_cli(cli: DocumentsCli) -> anyhow::Result<()> {
    let service = TaskDocumentService::new(cli.store);
    match cli.command {
        DocumentsCommand::Create(args) => {
            let document = service.create(CreateDocumentParams {
                task_id: args.task_id,
                event_id: args.event_id,
                document_type: Some(args.document_type),
                title: args.title,
                file_path: args.file_path,
                attachment_id: args.attachment_id,
                status: Some(DocumentStatus::Attached),
            })?;
            print_document(&document)?;
        }
        DocumentsCommand::Update(args) => {
            let document = service.update(
                &args.id,
                UpdateDocumentParams {
                    document_type: args.document_type,
                    title: args.title,
                    file_path: args.file_path,
                    attachment_id: args.attachment_id,
                    status: args.status,
                },
            )?;
            print_document(&document)?;
        }
        DocumentsCommand::Delete(args) => {
            if service.delete(&args.id)? {
                println!("deleted {}", args.id);
            } else {
                println!("document not found: {}", args.id);
            }
        }
        DocumentsCommand::List(args) => {
            let documents = service.list(DocumentFilter {
                task_id: args.task_id,
                event_id: args.event_id,
                document_type: args.document_type,
            })?;
            print_documents(&documents)?;
        }
        DocumentsCommand::Show(args) => {
            let Some(document) = service.find(&args.id)? else {
                anyhow::bail!("document not found: {}", args.id);
            };
            print_document(&document)?;
        }
        DocumentsCommand::Types => {
            for document_type in DocumentType::ALL {
                println!("{document_type}\t{}", document_type.label());
            }
        }
    }
    Ok(())
}

fn print_documents(documents: &[TaskDocument]) -> anyhow::Result<()> {
    let json = serde_json::to_string_pretty(documents)?;
    println!("{json}");
    Ok(())
}

fn print_document(document: &TaskDocument) -> anyhow::Result<()> {
    let json = serde_json::to_string_pretty(document)?;
    println!("{json}");
    Ok(())
}

fn parse_status(value: &str) -> Result<DocumentStatus, String> {
    match value {
        "draft" => Ok(DocumentStatus::Draft),
        "attached" => Ok(DocumentStatus::Attached),
        "archived" => Ok(DocumentStatus::Archived),
        _ => Err("status must be one of: draft, attached, archived".to_string()),
    }
}

fn validate_title(title: &str) -> anyhow::Result<()> {
    if title.trim().is_empty() {
        anyhow::bail!("title is required");
    }
    Ok(())
}

fn validate_attachment(
    file_path: &Option<PathBuf>,
    attachment_id: &Option<String>,
) -> anyhow::Result<()> {
    if file_path.is_none() && attachment_id.as_deref().is_none_or(str::is_empty) {
        anyhow::bail!("file_path or attachment_id is required");
    }
    Ok(())
}

fn next_document_id(document_count: usize) -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    format!("doc-{now}-{document_count}")
}

fn now_epoch_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;
    use tempfile::tempdir;

    fn service_for_test() -> (tempfile::TempDir, TaskDocumentService) {
        let temp_dir = tempdir().expect("tempdir");
        let service = TaskDocumentService::new(temp_dir.path().join("task-documents.json"));
        (temp_dir, service)
    }

    fn create_params(document_type: DocumentType) -> CreateDocumentParams {
        CreateDocumentParams {
            task_id: Some("task-1".to_string()),
            document_type: Some(document_type),
            title: "เอกสารทดสอบ".to_string(),
            file_path: Some(PathBuf::from("/tmp/document.pdf")),
            ..Default::default()
        }
    }

    #[test]
    fn creates_document_for_each_supported_type() {
        let (_temp_dir, service) = service_for_test();
        let mut documents = Vec::new();
        for document_type in DocumentType::ALL {
            documents.push(
                service
                    .create(create_params(document_type))
                    .expect("create"),
            );
        }

        let expected_types = vec![
            DocumentType::CashBill,
            DocumentType::CoRegistration,
            DocumentType::EventRequired,
            DocumentType::MeetingMinutes,
            DocumentType::Report,
        ];
        let actual_types = documents
            .iter()
            .map(|document| document.document_type.clone())
            .collect::<Vec<_>>();
        assert_eq!(actual_types, expected_types);
    }

    #[test]
    fn filters_documents_by_document_type() {
        let (_temp_dir, service) = service_for_test();
        let report = service
            .create(create_params(DocumentType::Report))
            .expect("create report");
        service
            .create(create_params(DocumentType::CashBill))
            .expect("create cash bill");

        let documents = service
            .list(DocumentFilter {
                document_type: Some(DocumentType::Report),
                ..Default::default()
            })
            .expect("list");

        assert_eq!(documents, vec![report]);
    }

    #[test]
    fn rejects_document_without_document_type() {
        let (_temp_dir, service) = service_for_test();
        let err = service
            .create(CreateDocumentParams {
                document_type: None,
                title: "missing type".to_string(),
                file_path: Some(PathBuf::from("/tmp/document.pdf")),
                ..Default::default()
            })
            .expect_err("missing document type should fail");

        assert_eq!(
            err.to_string(),
            "document_type is required before saving a task document"
        );
    }
}
