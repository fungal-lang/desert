/// Example: Serializing a Cap.toml-like structure to TOML
///
/// This demonstrates manual TOML serialization for configuration files
/// like Cap.toml (Fungal's package manager manifest).

use std::collections::HashMap;

// Mock structures for demonstration (would normally come from desert)
struct TomlSerializer {
    output: String,
}

impl TomlSerializer {
    fn new() -> Self {
        Self {
            output: String::new(),
        }
    }

    fn add_section(&mut self, name: &str) {
        self.output.push_str(&format!("[{}]\n", name));
    }

    fn add_array_section(&mut self, name: &str) {
        self.output.push_str(&format!("[[{}]]\n", name));
    }

    fn add_field(&mut self, key: &str, value: &str) {
        self.output.push_str(&format!("{} = {}\n", key, value));
    }

    fn add_array_field(&mut self, key: &str, values: &[&str]) {
        self.output.push_str(&format!("{} = [", key));
        for (i, val) in values.iter().enumerate() {
            if i > 0 {
                self.output.push_str(", ");
            }
            self.output.push_str(val);
        }
        self.output.push_str("]\n");
    }

    fn add_newline(&mut self) {
        self.output.push('\n');
    }

    fn finish(self) -> String {
        self.output
    }
}

// Example: Fungal Cap.toml structure
struct CapManifest {
    package: Package,
    dependencies: HashMap<String, String>,
    examples: Vec<Example>,
}

struct Package {
    name: String,
    version: String,
    authors: Vec<String>,
}

struct Example {
    name: String,
    path: String,
}

impl CapManifest {
    /// Serialize to TOML format
    fn to_toml(&self) -> String {
        let mut serializer = TomlSerializer::new();

        // [package] section
        serializer.add_section("package");
        serializer.add_field("name", &format!("\"{}\"", self.package.name));
        serializer.add_field("version", &format!("\"{}\"", self.package.version));

        // Authors array
        let authors: Vec<String> = self.package.authors
            .iter()
            .map(|a| format!("\"{}\"", a))
            .collect();
        let author_refs: Vec<&str> = authors.iter().map(|s| s.as_str()).collect();
        serializer.add_array_field("authors", &author_refs);
        serializer.add_newline();

        // [dependencies] section
        if !self.dependencies.is_empty() {
            serializer.add_section("dependencies");
            let mut deps: Vec<_> = self.dependencies.iter().collect();
            deps.sort_by_key(|(k, _)| *k);

            for (name, version) in deps {
                serializer.add_field(name, &format!("\"{}\"", version));
            }
            serializer.add_newline();
        }

        // [[examples]] array of tables
        for example in &self.examples {
            serializer.add_array_section("examples");
            serializer.add_field("name", &format!("\"{}\"", example.name));
            serializer.add_field("path", &format!("\"{}\"", example.path));
            serializer.add_newline();
        }

        serializer.finish()
    }
}

fn main() {
    // Create a sample Cap manifest
    let manifest = CapManifest {
        package: Package {
            name: "my-fungal-project".to_string(),
            version: "0.1.0".to_string(),
            authors: vec![
                "Alice <alice@example.com>".to_string(),
                "Bob <bob@example.com>".to_string(),
            ],
        },
        dependencies: {
            let mut deps = HashMap::new();
            deps.insert("fungal-std".to_string(), "0.1.0".to_string());
            deps.insert("desert".to_string(), "0.1.0".to_string());
            deps
        },
        examples: vec![
            Example {
                name: "hello".to_string(),
                path: "examples/hello.fungal".to_string(),
            },
            Example {
                name: "fibonacci".to_string(),
                path: "examples/fibonacci.fungal".to_string(),
            },
        ],
    };

    // Serialize to TOML
    let toml = manifest.to_toml();

    println!("Generated Cap.toml:\n");
    println!("{}", toml);
}

// Expected output:
// [package]
// name = "my-fungal-project"
// version = "0.1.0"
// authors = ["Alice <alice@example.com>", "Bob <bob@example.com>"]
//
// [dependencies]
// desert = "0.1.0"
// fungal-std = "0.1.0"
//
// [[examples]]
// name = "hello"
// path = "examples/hello.fungal"
//
// [[examples]]
// name = "fibonacci"
// path = "examples/fibonacci.fungal"
