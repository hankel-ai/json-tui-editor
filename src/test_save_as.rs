use serde_json::Value;
use json_tui_editor::json_tree::JsonTree;

fn main() {
    // Load original
    let content = std::fs::read_to_string("test.json").unwrap();
    let original: Value = serde_json::from_str(&content).unwrap();
    
    println!("=== Original ===");
    println!("Keys: {:?}", 
        if let Value::Object(obj) = &original { 
            obj.keys().cloned().collect::<Vec<_>>() 
        } else { 
            vec![] 
        });
    
    // Create tree and get JSON back
    let tree = JsonTree::new(original.clone());
    let output = tree.to_json();
    
    // Serialize (simulating Save As)
    let output_str = serde_json::to_string_pretty(&output).unwrap();
    
    println!("\n=== After tree reconstruction ===");
    println!("Keys: {:?}", 
        if let Value::Object(obj) = &output { 
            obj.keys().cloned().collect::<Vec<_>>() 
        } else { 
            vec![] 
        });
    
    // Write to file
    std::fs::write("test_output.json", &output_str).unwrap();
    
    // Verify
    let saved = std::fs::read_to_string("test_output.json").unwrap();
    let reparsed: Value = serde_json::from_str(&saved).unwrap();
    
    println!("\n=== Verification ===");
    println!("Match: {}", original == reparsed);
    
    if original != reparsed {
        println!("ERROR: Data corruption detected!");
        
        // Detailed comparison
        if let (Value::Object(orig_obj), Value::Object(rep_obj)) = (&original, &reparsed) {
            println!("\nOriginal has {} keys", orig_obj.len());
            println!("Reparsed has {} keys", rep_obj.len());
            
            for key in orig_obj.keys() {
                if !rep_obj.contains_key(key) {
                    println!("Missing key: {}", key);
                }
            }
            
            for key in rep_obj.keys() {
                if !orig_obj.contains_key(key) {
                    println!("Extra key: {}", key);
                }
            }
        }
        
        std::process::exit(1);
    } else {
        println!("SUCCESS: Data preserved correctly!");
    }
}
