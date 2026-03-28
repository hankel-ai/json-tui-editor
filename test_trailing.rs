use serde_json::Value;

fn main() {
    let content = std::fs::read_to_string("test.json").unwrap();
    let value: Value = serde_json::from_str(&content).unwrap();
    
    let value_str = serde_json::to_string(&value).unwrap();
    println!("Original content length: {}", content.len());
    println!("Parsed JSON string length: {}", value_str.len());
    println!("Original content ends with: {:?}", &content[content.len()-20..]);
    println!("Parsed JSON ends with: {:?}", &value_str[value_str.len()-20..]);
    
    if content.len() > value_str.len() {
        let trailing = &content[value_str.len()..];
        println!("Trailing content: {:?}", trailing);
    } else {
        println!("No trailing content");
    }
}
