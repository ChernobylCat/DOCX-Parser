use std::fs;

// Import your library
mod lib;
use lib::{parse_docx_from_bytes, ExamPaper, QuestionBlock};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Example 1: Parse from file
    let docx_data = fs::read("sample_exam.docx")?;
    let exam_paper = parse_docx_from_bytes(&docx_data)?;
    
    // Display extracted questions
    println!("Total Questions: {}", exam_paper.questions.len());
    println!("Total Assets: {}\n", exam_paper.assets.len());
    
    for question in &exam_paper.questions {
        println!("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");
        println!("Question #{}", question.id);
        println!("Text: {}", question.text_content);
        
        if !question.attached_images.is_empty() {
            println!("📷 Attached Images:");
            for img in &question.attached_images {
                let size = exam_paper.assets.get(img)
                    .map(|data| data.len())
                    .unwrap_or(0);
                println!("  - {} ({} bytes)", img, size);
            }
        }
        println!();
    }
    
    // Example 2: Export images to disk
    for (filename, binary_data) in &exam_paper.assets {
        if !binary_data.is_empty() {
            let output_path = format!("output/{}", filename);
            fs::create_dir_all("output")?;
            fs::write(&output_path, binary_data)?;
            println!("✅ Saved: {}", output_path);
        }
    }
    
    // Example 3: JSON serialization (requires serde)
    // You could add serde derives to the structs for easy JSON export
    
    // Example 4: Advanced - Filter questions with images only
    let questions_with_images: Vec<&QuestionBlock> = exam_paper.questions
        .iter()
        .filter(|q| !q.attached_images.is_empty())
        .collect();
    
    println!("\nQuestions with images: {}", questions_with_images.len());
    
    Ok(())
}
