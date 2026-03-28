#!/bin/bash

# Create a test file
cat > /tmp/test_original.json << 'ENDJSON'
{
  "name": "test",
  "value": 42,
  "items": [1, 2, 3]
}
ENDJSON

# Copy it to workspace
cp /tmp/test_original.json test_input.json

# Run a direct test using Rust code
cat > /tmp/test_save.rs << 'RUSTCODE'
use serde_json::Value;

fn main() {
    // Load original
    let content = std::fs::read_to_string("/c/Users/admin/OneDrive/OpenCodeSandbox/json-tui-editor/test_input.json").unwrap();
    let value: Value = serde_json::from_str(&content).unwrap();
    
    // Simulate Save As - serialize and write to new file
    let json_string = serde_json::to_string_pretty(&value).unwrap();
    std::fs::write("/c/Users/admin/OneDrive/OpenCodeSandbox/json-tui-editor/test_output.json", &json_string).unwrap();
    
    // Verify the output
    let output_content = std::fs::read_to_string("/c/Users/admin/OneDrive/OpenCodeSandbox/json-tui-editor/test_output.json").unwrap();
    let parsed: Value = serde_json::from_str(&output_content).unwrap();
    
    println!("Original:");
    println!("{}", content);
    println!("\nOutput:");
    println!("{}", output_content);
    println!("\nValidation passed: {}", parsed == value);
}
RUSTCODE

cd /c/Users/admin/OneDrive/OpenCodeSandbox/json-tui-editor && bash -l -c "rustc /tmp/test_save.rs --extern serde_json=/home/agent/.cargo/registry/src/index.crates.io-*/serde_json-*/src/lib.rs -o /tmp/test_save 2>&1 || echo 'Compiling with cargo instead'"
