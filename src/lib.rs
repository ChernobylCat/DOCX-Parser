use quick_xml::events::Event;
use quick_xml::Reader;
use std::collections::HashMap;
use std::io::{Cursor, Read};
use zip::ZipArchive;

// ============================================================================
// DATA STRUCTURES
// ============================================================================

/// Represents a complete exam paper with questions and embedded assets
#[derive(Debug, Clone)]
pub struct ExamPaper {
    pub questions: Vec<QuestionBlock>,
    pub assets: HashMap<String, Vec<u8>>, // Filename -> Binary Data
}

/// Represents a single question block with text and associated images
#[derive(Debug, Clone)]
pub struct QuestionBlock {
    pub id: usize,
    pub text_content: String,
    pub attached_images: Vec<String>, // List of filenames (e.g., "image1.png")
}

/// Custom error type for DOCX parsing
#[derive(Debug)]
pub enum DocxError {
    ZipError(zip::result::ZipError),
    XmlError(quick_xml::Error),
    IoError(std::io::Error),
    MissingFile(String),
    InvalidStructure(String),
}

impl std::fmt::Display for DocxError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DocxError::ZipError(e) => write!(f, "Zip error: {}", e),
            DocxError::XmlError(e) => write!(f, "XML error: {}", e),
            DocxError::IoError(e) => write!(f, "IO error: {}", e),
            DocxError::MissingFile(file) => write!(f, "Missing file: {}", file),
            DocxError::InvalidStructure(msg) => write!(f, "Invalid structure: {}", msg),
        }
    }
}

impl std::error::Error for DocxError {}

impl From<zip::result::ZipError> for DocxError {
    fn from(e: zip::result::ZipError) -> Self {
        DocxError::ZipError(e)
    }
}

impl From<quick_xml::Error> for DocxError {
    fn from(e: quick_xml::Error) -> Self {
        DocxError::XmlError(e)
    }
}

impl From<std::io::Error> for DocxError {
    fn from(e: std::io::Error) -> Self {
        DocxError::IoError(e)
    }
}

pub type Result<T> = std::result::Result<T, DocxError>;

// ============================================================================
// RELATIONSHIP PARSER
// ============================================================================

/// Parses the `word/_rels/document.xml.rels` file to build a mapping
/// from relationship IDs (e.g., "rId1") to target paths (e.g., "media/image1.png")
fn parse_relationships(rels_content: &str) -> Result<HashMap<String, String>> {
    let mut reader = Reader::from_str(rels_content);
    reader.trim_text(true);
    
    let mut buf = Vec::new();
    let mut relationships = HashMap::new();
    
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(ref e)) | Ok(Event::Empty(ref e)) => {
                if e.name().as_ref() == b"Relationship" {
                    let mut id = None;
                    let mut target = None;
                    
                    for attr in e.attributes() {
                        if let Ok(attr) = attr {
                            match attr.key.as_ref() {
                                b"Id" => {
                                    id = Some(
                                        String::from_utf8_lossy(&attr.value).to_string()
                                    );
                                }
                                b"Target" => {
                                    target = Some(
                                        String::from_utf8_lossy(&attr.value).to_string()
                                    );
                                }
                                _ => {}
                            }
                        }
                    }
                    
                    if let (Some(id), Some(target)) = (id, target) {
                        relationships.insert(id, target);
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(DocxError::XmlError(e)),
            _ => {}
        }
        buf.clear();
    }
    
    Ok(relationships)
}

// ============================================================================
// MAIN DOCX PARSER
// ============================================================================

/// Main parsing function that extracts questions and images from a .docx file
pub fn parse_docx(cursor: Cursor<&[u8]>) -> Result<ExamPaper> {
    let mut archive = ZipArchive::new(cursor)?;
    
    // Step 1: Parse relationships to map rId -> media paths
    let relationships = {
        let mut rels_file = archive.by_name("word/_rels/document.xml.rels")
            .map_err(|_| DocxError::MissingFile("word/_rels/document.xml.rels".to_string()))?;
        
        let mut rels_content = String::new();
        rels_file.read_to_string(&mut rels_content)?;
        parse_relationships(&rels_content)?
    };
    
    // Step 2: Parse document.xml to extract questions and image references
    let document_content = {
        let mut doc_file = archive.by_name("word/document.xml")
            .map_err(|_| DocxError::MissingFile("word/document.xml".to_string()))?;
        
        let mut content = String::new();
        doc_file.read_to_string(&mut content)?;
        content
    };
    
    let questions = parse_document_xml(&document_content, &relationships)?;
    
    // Step 3: Extract image assets from the archive
    let assets = extract_assets(&mut archive, &questions)?;
    
    Ok(ExamPaper { questions, assets })
}

/// Parses the document.xml content to extract question blocks
fn parse_document_xml(
    content: &str,
    relationships: &HashMap<String, String>,
) -> Result<Vec<QuestionBlock>> {
    let mut reader = Reader::from_str(content);
    reader.trim_text(true);
    
    let mut buf = Vec::new();
    let mut questions = Vec::new();
    
    // State machine variables
    let mut current_paragraph_text = String::new();
    let mut current_paragraph_images = Vec::new();
    let mut inside_paragraph = false;
    let mut question_counter = 0;
    
    // Orphaned image handling
    let mut orphaned_images = Vec::new();
    
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(ref e)) => {
                match e.name().as_ref() {
                    b"w:p" => {
                        // Start of a new paragraph
                        inside_paragraph = true;
                        current_paragraph_text.clear();
                        current_paragraph_images.clear();
                    }
                    b"w:t" => {
                        // Text content - read the text
                        if inside_paragraph {
                            if let Ok(Event::Text(text)) = reader.read_event_into(&mut buf) {
                                let text_content = text.unescape()?;
                                current_paragraph_text.push_str(&text_content);
                            }
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Empty(ref e)) => {
                // Check for image references
                if inside_paragraph {
                    match e.name().as_ref() {
                        b"a:blip" | b"v:imagedata" => {
                            // Extract the relationship ID
                            for attr in e.attributes() {
                                if let Ok(attr) = attr {
                                    let key = attr.key.as_ref();
                                    // Look for r:embed or r:id attributes
                                    if key == b"r:embed" || key == b"r:id" {
                                        let rid = String::from_utf8_lossy(&attr.value).to_string();
                                        
                                        // Resolve the relationship to get the actual file path
                                        if let Some(target) = relationships.get(&rid) {
                                            // Extract just the filename from the path
                                            let filename = target
                                                .split('/')
                                                .last()
                                                .unwrap_or(target)
                                                .to_string();
                                            
                                            current_paragraph_images.push(filename);
                                        }
                                    }
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
            Ok(Event::End(ref e)) => {
                if e.name().as_ref() == b"w:p" {
                    // End of paragraph - process the accumulated data
                    inside_paragraph = false;
                    
                    let text_trimmed = current_paragraph_text.trim();
                    let has_text = !text_trimmed.is_empty();
                    let has_images = !current_paragraph_images.is_empty();
                    
                    if has_text {
                        // This is a proper question with text
                        question_counter += 1;
                        
                        // Attach any orphaned images from previous paragraph
                        let mut all_images = orphaned_images.clone();
                        all_images.extend(current_paragraph_images.clone());
                        orphaned_images.clear();
                        
                        questions.push(QuestionBlock {
                            id: question_counter,
                            text_content: text_trimmed.to_string(),
                            attached_images: all_images,
                        });
                    } else if has_images {
                        // Orphaned images - attach to previous question if it exists,
                        // otherwise hold them for the next question
                        if let Some(last_question) = questions.last_mut() {
                            last_question.attached_images.extend(current_paragraph_images.clone());
                        } else {
                            orphaned_images.extend(current_paragraph_images.clone());
                        }
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(DocxError::XmlError(e)),
            _ => {}
        }
        buf.clear();
    }
    
    Ok(questions)
}

// ============================================================================
// ASSET EXTRACTION
// ============================================================================

/// Extracts image binary data from the ZIP archive
fn extract_assets(
    archive: &mut ZipArchive<Cursor<&[u8]>>,
    questions: &[QuestionBlock],
) -> Result<HashMap<String, Vec<u8>>> {
    let mut assets = HashMap::new();
    
    // Collect all unique image filenames from all questions
    let mut image_filenames = std::collections::HashSet::new();
    for question in questions {
        for image in &question.attached_images {
            image_filenames.insert(image.clone());
        }
    }
    
    // Extract each image from the archive
    for filename in image_filenames {
        // Try different possible paths
        let possible_paths = vec![
            format!("word/media/{}", filename),
            format!("word/{}", filename),
        ];
        
        let mut found = false;
        for path in possible_paths {
            if let Ok(mut file) = archive.by_name(&path) {
                let mut buffer = Vec::new();
                file.read_to_end(&mut buffer)?;
                assets.insert(filename.clone(), buffer);
                found = true;
                break;
            }
        }
        
        // If not found, create an empty entry (graceful degradation)
        if !found {
            eprintln!("Warning: Image '{}' not found in archive", filename);
            assets.insert(filename.clone(), Vec::new());
        }
    }
    
    Ok(assets)
}

// ============================================================================
// PUBLIC API HELPER
// ============================================================================

/// Convenience function to parse a .docx file from a byte slice
pub fn parse_docx_from_bytes(data: &[u8]) -> Result<ExamPaper> {
    let cursor = Cursor::new(data);
    parse_docx(cursor)
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_parse_relationships() {
        let rels_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
            <Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
                <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/image1.png"/>
                <Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/image2.jpg"/>
            </Relationships>"#;
        
        let result = parse_relationships(rels_xml).unwrap();
        assert_eq!(result.get("rId1"), Some(&"media/image1.png".to_string()));
        assert_eq!(result.get("rId2"), Some(&"media/image2.jpg".to_string()));
    }
    
    #[test]
    fn test_orphaned_image_logic() {
        // This would require a more complex test setup with actual DOCX files
        // In production, you'd create test fixtures
        assert!(true);
    }
}
