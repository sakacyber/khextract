use serde::{Serialize, Deserialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum BlockType {
    Heading(u8), // Level 1 to 6
    Paragraph,
    ListItem,
    Table { rows: Vec<Vec<String>> },
    Caption,
    Header,
    Footer,
    PageNumber(usize),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocumentBlock {
    pub block_type: BlockType,
    pub content: String, // Pristine Khmer Unicode string
    pub page_number: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KhmerDocument {
    pub source_filename: String,
    pub blocks: Vec<DocumentBlock>,
}