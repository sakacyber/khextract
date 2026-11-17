

#[cfg(test)]
mod tests {
    use doc_analyzer::model::{KhmerDocument, DocumentBlock, BlockType};
    use doc_analyzer::analyzer::analyze_structure;

    #[test]
    fn test_khmer_unicode_roundtrip() {
        let sample_khmer_text = "ព្រះរាជាណាចក្រកម្ពុជា\nជាតិ សាសនា ព្រះមហាក្សត្រ\nជំពូកទី ១\nសេចក្តីផ្តើម";
        let doc = analyze_structure("test.txt", sample_khmer_text);

        assert_eq!(doc.source_filename, "test.txt");
        assert!(doc.blocks.len() >= 3);

        // Verify Khmer string preservation without mojibake or alteration
        assert_eq!(doc.blocks[0].content, "ព្រះរាជាណាចក្រកម្ពុជា");
        assert_eq!(doc.blocks[2].content, "ជំពូកទី ១");

        match doc.blocks[2].block_type {
            BlockType::Heading(1) => (),
            _ => panic!("Expected Heading Level 1 for ជំពូក"),
        }
    }
}