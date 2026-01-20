# Primal Meteor - DOCX Parser

> 📄 **Zero-Panic Rust DOCX Library** - A robust library for extracting questions and images from Microsoft Word documents, designed for exam/quiz processing.

## 📋 Overview

Primal Meteor is a Rust library for parsing `.docx` files with a focus on extracting exam questions and their associated images. It handles orphaned images gracefully and provides structured output.

### Key Features
- 🦀 **Pure Rust** - No external dependencies beyond `zip` and `quick-xml`
- 📝 **Question Extraction** - Parses paragraphs into structured `QuestionBlock`s
- 🖼️ **Image Association** - Maps images to their containing questions
- 🔗 **Relationship Parsing** - Resolves image references via OOXML relationships
- ⚡ **Stream Processing** - Memory-efficient XML parsing
- ✅ **Error Handling** - Custom error types, no panics

---

## 🛠️ Tech Stack

| Dependency | Version | Purpose |
|------------|---------|---------|
| `zip` | 0.6 | ZIP archive extraction |
| `quick-xml` | 0.31 | XML stream parsing |

---

## 📁 API

### Core Types

```rust
/// Complete exam paper with questions and binary assets
pub struct ExamPaper {
    pub questions: Vec<QuestionBlock>,
    pub assets: HashMap<String, Vec<u8>>,
}

/// Single question with text and associated images
pub struct QuestionBlock {
    pub id: usize,
    pub text_content: String,
    pub attached_images: Vec<String>,
}
```

### Main Functions

```rust
/// Parse from byte slice
pub fn parse_docx_from_bytes(data: &[u8]) -> Result<ExamPaper>

/// Parse from cursor
pub fn parse_docx(cursor: Cursor<&[u8]>) -> Result<ExamPaper>
```

---

## 🚀 Usage

### Add to Cargo.toml
```toml
[dependencies]
docx-parser = { path = "./primal-meteor" }
```

### Basic Example
```rust
use docx_parser::parse_docx_from_bytes;
use std::fs;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let data = fs::read("exam.docx")?;
    let paper = parse_docx_from_bytes(&data)?;
    
    for question in &paper.questions {
        println!("Q{}: {}", question.id, question.text_content);
        for img in &question.attached_images {
            println!("  - Image: {}", img);
        }
    }
    
    Ok(())
}
```

---

## 📊 How It Works

### 1. Archive Extraction
Opens the `.docx` (ZIP) archive and reads:
- `word/_rels/document.xml.rels` - Image relationship mappings
- `word/document.xml` - Main document content
- `word/media/*` - Embedded images

### 2. Relationship Resolution
Parses the `.rels` file to map `rId` references to actual file paths.

### 3. Document Parsing
Uses state machine to:
- Track paragraph boundaries (`<w:p>`)
- Extract text content (`<w:t>`)
- Detect image references (`<a:blip>`, `<v:imagedata>`)

### 4. Orphan Handling
Images without text in their paragraph are attached to:
- Previous question (if one exists)
- Next question (if no previous exists)

---

## 🧪 Testing

```bash
cd primal-meteor

# Run tests
cargo test

# Run with verbose output
cargo test -- --nocapture
```

---

## 📝 Error Types

```rust
pub enum DocxError {
    ZipError(zip::result::ZipError),
    XmlError(quick_xml::Error),
    IoError(std::io::Error),
    MissingFile(String),
    InvalidStructure(String),
}
```

---

## 📄 License
MIT
