# DOCX-Parser

> **Zero-Panic Rust DOCX Library** - High-performance library for parsing .docx files and extracting distinct content.

---

**DOCX-Parser** is a fast, streaming, safe Rust library designed for parsing Microsoft Word documents (`.docx`). It specializes in extracting text and images, resolving relationships, and handling malformed content gracefully without panicking.

## ⚡ Key Features

- **Safe**          : Zero-panic error handling strategy.
- **Fast**          : Stream-based XML parsing using `quick-xml`.
- **Extraction**    : Efficient content extraction for RAG or processing pipelines.
- **Lightweight**   : Minimal dependencies (`zip`, `quick-xml`).

## 🛠 Tech Stack

| Crate       | Logic              |
|-------------|--------------------|
| `zip`       | Archive extraction |
| `quick-xml` | XML parsing        |
| `thiserror` | Error definition   |

## 🚀 Usage

Add to your `Cargo.toml`:

```toml
[dependencies]
docx-parser = { path = "." }
```

### Example

```rust
use docx_parser::parse_docx_from_bytes;
use std::fs;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let data = fs::read("document.docx")?;
    let paper = parse_docx_from_bytes(&data)?;
    
    for question in paper.questions {
        println!("{}", question.text_content);
    }
    
    Ok(())
}
```

## 🧪 Testing

```bash
cargo test
```

## 📄 License
MIT
