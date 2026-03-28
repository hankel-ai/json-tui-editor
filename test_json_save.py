import json

# Read original
with open('test.json', 'r') as f:
    original = f.read()

print("=== ORIGINAL FILE ===")
print(original)
print(f"Length: {len(original)}")

# Parse
value = json.loads(original)
print("\n=== PARSED VALUE ===")
print(json.dumps(value, indent=2))

# Serialize (simulating Save As)
output = json.dumps(value, indent=2)
print("\n=== OUTPUT (Save As) ===")
print(output)
print(f"Length: {len(output)}")

# Write to new file
with open('test_save_as.json', 'w') as f:
    f.write(output)

# Verify
with open('test_save_as.json', 'r') as f:
    verify = f.read()
    
reparsed = json.loads(verify)
print("\n=== VERIFICATION ===")
print(f"Data matches: {reparsed == value}")

if reparsed != value:
    print("ERROR: Data corruption detected!")
    print("Original keys:", value.keys())
    print("Reparsed keys:", reparsed.keys())
