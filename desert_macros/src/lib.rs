extern crate proc_macro;

use proc_macro::TokenStream;
use quote::quote;
use syn::{parse_macro_input, Data, DeriveInput, Fields};

#[proc_macro_derive(Serialize)]
pub fn serialize_derive(input: TokenStream) -> TokenStream {
    let ast = parse_macro_input!(input as DeriveInput);
    impl_serialize(&ast)
}

fn impl_serialize(ast: &DeriveInput) -> TokenStream {
    let name = &ast.ident;
    let serialize_impl = match &ast.data {
        Data::Struct(data_struct) => {
            let fields_serialization = match &data_struct.fields {
                Fields::Named(fields) => {
                    let serialize_fields = fields.named.iter().map(|field| {
                        let field_name = &field.ident;
                        let field_name_str = field_name.as_ref().unwrap().to_string();
                        quote! {
                            let #field_name = serializer.serialize(&self.#field_name);
                            format!("\"{}\": {}", #field_name_str, #field_name)
                        }
                    });

                    quote! {
                        let serialized_fields: Vec<String> = vec![#(#serialize_fields),*];
                        format!("{{ {} }}", serialized_fields.join(", "))
                    }
                }
                _ => unimplemented!("Serialize only supports named fields for now."),
            };

            quote! {
                impl Serialize for #name {
                    fn serialize<T: Serializer>(&self, serializer: &T) -> String {
                        #fields_serialization
                    }
                }
            }
        }
        _ => unimplemented!("Serialize only supports structs for now."),
    };

    serialize_impl.into()
}

#[proc_macro_derive(Deserialize)]
pub fn deserialize_derive(input: TokenStream) -> TokenStream {
    let ast = parse_macro_input!(input as DeriveInput);
    impl_deserialize(&ast)
}

fn impl_deserialize(ast: &DeriveInput) -> TokenStream {
    let name = &ast.ident;
    let deserialize_impl = match &ast.data {
        Data::Struct(data_struct) => {
            let fields_deserialization = match &data_struct.fields {
                Fields::Named(fields) => {
                    let deserialize_fields = fields.named.iter().map(|field| {
                        let field_name = &field.ident;
                        let field_name_str = field_name.as_ref().unwrap().to_string();
                        quote! {
                            let #field_name = {
                                let value = map.get(#field_name_str)
                                    .ok_or_else(|| format!("Missing field: {}", #field_name_str))?;
                                deserializer.deserialize::<_>(&value)
                                    .map_err(|e| format!("Failed to deserialize field {}: {}", #field_name_str, e))?
                            };
                        }
                    });

                    let field_names = fields.named.iter().map(|field| {
                        let field_name = &field.ident;
                        quote! { #field_name }
                    });

                    quote! {
                        let map: std::collections::HashMap<String, String> = serde_json::from_str(input)
                            .map_err(|e| format!("Failed to parse input JSON: {}", e))?;
                        #(#deserialize_fields)*
                        Ok(#name { #(#field_names),* })
                    }
                }
                _ => unimplemented!("Deserialize only supports named fields for now."),
            };

            quote! {
                impl Deserialize for #name {
                    fn deserialize<D: Deserializer + ?Sized>(deserializer: &D, input: &str) -> Result<Self, String> {
                        #fields_deserialization
                    }
                }
            }
        }
        _ => unimplemented!("Deserialize only supports structs for now."),
    };

    deserialize_impl.into()
}
