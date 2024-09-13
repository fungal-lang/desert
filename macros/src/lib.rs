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

    match &ast.data {
        Data::Struct(data_struct) => match &data_struct.fields {
            Fields::Named(fields) => {
                let serialize_fields = fields.named.iter().map(|field| {
                    let field_name = &field.ident;
                    let field_name_str = field_name.as_ref().unwrap().to_string();

                    quote! {
                        format!("\"{}\": {}", #field_name_str, ::core::serialization::Serializer::serialize_string(serializer, &self.#field_name.to_string()))
                    }
                });

                quote! {
                    impl ::core::serialization::Serializable for #name {
                        fn serialize<S: ::core::serialization::Serializer + ?Sized>(&self, serializer: &S) -> String {
                            let fields: Vec<String> = vec![#(#serialize_fields),*];
                            format!("{{ {} }}", fields.join(", "))
                        }
                    }
                }
            }
            Fields::Unnamed(fields) => {
                let serialize_fields = fields.unnamed.iter().enumerate().map(|(i, _)| {
                    let field_index = syn::Index::from(i);
                    quote! {
                        ::core::serialization::Serializer::serialize_string(serializer, &self.#field_index.to_string())
                    }
                });

                quote! {
                    impl ::core::serialization::Serializable for #name {
                        fn serialize<S: ::core::serialization::Serializer + ?Sized>(&self, serializer: &S) -> String {
                            let fields: Vec<String> = vec![#(#serialize_fields),*];
                            format!("[{}]", fields.join(", "))
                        }
                    }
                }
            }
            Fields::Unit => {
                quote! {
                    impl ::core::serialization::Serializable for #name {
                        fn serialize<S: ::core::serialization::Serializer + ?Sized>(&self, _: &S) -> String {
                            format!("\"{}\"", stringify!(#name))
                        }
                    }
                }
            }
        },
        Data::Enum(data_enum) => {
            let serialize_variants = data_enum.variants.iter().map(|variant| {
                let variant_name = &variant.ident;
                match &variant.fields {
                    Fields::Named(fields) => {
                        let serialize_fields = fields.named.iter().map(|field| {
                            let field_name = &field.ident;
                            let field_name_str = field_name.as_ref().unwrap().to_string();
                            quote! {
                                format!("\"{}\": {}", #field_name_str, ::core::serialization::Serializer::serialize_string(serializer, &self.#field_name.to_string()))
                            }
                        });

                        quote! {
                            Self::#variant_name { .. } => {
                                let fields: Vec<String> = vec![#(#serialize_fields),*];
                                format!("{{ \"{}\": {{ {} }} }}", stringify!(#variant_name), fields.join(", "))
                            }
                        }
                    }
                    Fields::Unnamed(fields) => {
                        let serialize_fields = fields.unnamed.iter().enumerate().map(|(i, _)| {
                            let field_index = syn::Index::from(i);
                            quote! {
                                ::core::serialization::Serializer::serialize_string(serializer, &self.#field_index.to_string())
                            }
                        });

                        quote! {
                            Self::#variant_name(..) => {
                                let fields: Vec<String> = vec![#(#serialize_fields),*];
                                format!("{{ \"{}\": [{}] }}", stringify!(#variant_name), fields.join(", "))
                            }
                        }
                    }
                    Fields::Unit => {
                        quote! {
                            Self::#variant_name => format!("\"{}\"", stringify!(#variant_name)),
                        }
                    }
                }
            });

            quote! {
                impl ::core::serialization::Serializable for #name {
                    fn serialize<S: ::core::serialization::Serializer + ?Sized>(&self, serializer: &S) -> String {
                        match self {
                            #(#serialize_variants),*
                        }
                    }
                }
            }
        }
        _ => unimplemented!("Serialize only supports named fields, unnamed fields, unit structs, and enums for now."),
    }
        .into()
}

#[proc_macro_derive(Deserialize)]
pub fn deserialize_derive(input: TokenStream) -> TokenStream {
    let ast = parse_macro_input!(input as DeriveInput);
    impl_deserialize(&ast)
}

fn impl_deserialize(ast: &DeriveInput) -> TokenStream {
    let name = &ast.ident;

    match &ast.data {
        Data::Struct(data_struct) => match &data_struct.fields {
            Fields::Named(fields) => {
                let deserialize_fields = fields.named.iter().map(|field| {
                    let field_name = &field.ident;
                    let field_name_str = field_name.as_ref().unwrap().to_string();
                    let field_type = &field.ty;

                    quote! {
                        let #field_name: #field_type = map.get(#field_name_str)
                            .ok_or_else(|| format!("Missing field: {}", #field_name_str))
                            .and_then(|value| deserializer.deserialize::<#field_type>(value.trim_matches('"'))
                            .map_err(|e| format!("Failed to deserialize field {}: {}", #field_name_str, e)))?;
                    }
                });

                let field_names = fields.named.iter().map(|field| {
                    let field_name = &field.ident;
                    quote! { #field_name }
                });

                quote! {
impl ::core::serialization::Deserializable for #name {
    fn deserialize<D: ::core::serialization::Deserializer + ?Sized>(deserializer: &D, input: &str) -> Result<Self, String> {
        let map: std::collections::HashMap<String, String> = input.trim_matches(|c| c == '{' || c == '}')
            .split(", ")
            .map(|s| {
                let parts: Vec<&str> = s.splitn(2, ": ").collect();
                let key = parts.get(0).unwrap().trim_matches(|c| c == '"' || c == ' ').to_string();
                let value = parts.get(1).unwrap().trim().to_string();
                (key, value)
            })
            .collect();

                            #(#deserialize_fields)*

                            Ok(#name { #(#field_names),* })
                        }
                    }
                }
            }
            Fields::Unnamed(fields) => {
                let deserialize_fields = fields.unnamed.iter().enumerate().map(|(i, field)| {
                    let field_index = syn::Index::from(i);
                    let field_type = &field.ty;

                    quote! {
                        let field_#field_index: #field_type = {
                            let value = fields.next().ok_or_else(|| format!("Missing field at index {}", #field_index))?;
                            deserializer.deserialize::<#field_type>(value.trim_matches('"'))
                                .map_err(|e| format!("Failed to deserialize field at index {}: {}", #field_index, e))?
                        };
                    }
                });

                let field_values = (0..fields.unnamed.len()).map(|i| {
                    let field_index = syn::Index::from(i);
                    quote! { field_#field_index }
                });

                quote! {
                    impl ::core::serialization::Deserializable for #name {
                        fn deserialize<D: ::core::serialization::Deserializer + ?Sized>(deserializer: &D, input: &str) -> Result<Self, String> {
                            let fields = input.trim_matches(|c| c == '[' || c == ']').split(", ").peekable();

                            #(#deserialize_fields)*

                            Ok(#name(#(#field_values),*))
                        }
                    }
                }
            }
            Fields::Unit => {
                quote! {
                    impl ::core::serialization::Deserializable for #name {
                        fn deserialize<D: ::core::serialization::Deserializer + ?Sized>(_: &D, input: &str) -> Result<Self, String> {
                            if input.trim() == stringify!(#name) {
                                Ok(#name)
                            } else {
                                Err(format!("Expected unit struct {}, found: {}", stringify!(#name), input))
                            }
                        }
                    }
                }
            }
        },
        Data::Enum(data_enum) => {
            let deserialize_variants = data_enum.variants.iter().map(|variant| {
                let variant_name = &variant.ident;
                match &variant.fields {
                    Fields::Named(fields) => {
                        let deserialize_fields = fields.named.iter().map(|field| {
                            let field_name = &field.ident;
                            let field_name_str = field_name.as_ref().unwrap().to_string();
                            let field_type = &field.ty;

                            quote! {
                                let #field_name: #field_type = map.get(#field_name_str)
                                    .ok_or_else(|| format!("Missing field: {}", #field_name_str))
                                    .and_then(|value| deserializer.deserialize::<#field_type>(value.trim_matches('"'))
                                    .map_err(|e| format!("Failed to deserialize field {}: {}", #field_name_str, e)))?;
                            }
                        });

                        let field_names = fields.named.iter().map(|field| {
                            let field_name = &field.ident;
                            quote! { #field_name }
                        });

                        quote! {
stringify!(#variant_name) => {
    let map: std::collections::HashMap<String, String> = variant_body.trim_matches(|c| c == '{' || c == '}')
        .split(", ")
        .map(|s| {
            let parts: Vec<&str> = s.splitn(2, ": ").collect();
            let key = parts.get(0).unwrap().trim_matches(|c| c == '"' || c == ' ').to_string();
            let value = parts.get(1).unwrap().trim().to_string();
            (key, value)
        })
        .collect();

                                #(#deserialize_fields)*

                                Ok(Self::#variant_name { #(#field_names),* })
                            }
                        }
                    }
                    Fields::Unnamed(fields) => {
                        let deserialize_fields = fields.unnamed.iter().enumerate().map(|(i, field)| {
                            let field_index = syn::Index::from(i);
                            let field_type = &field.ty;

                            quote! {
                                let field_#field_index: #field_type = {
                                    let value = fields.next().ok_or_else(|| format!("Missing field at index {}", #field_index))?;
                                    deserializer.deserialize::<#field_type>(value.trim_matches('"'))
                                        .map_err(|e| format!("Failed to deserialize field at index {}: {}", #field_index, e))?
                                };
                            }
                        });

                        let field_values = (0..fields.unnamed.len()).map(|i| {
                            let field_index = syn::Index::from(i);
                            quote! { field_#field_index }
                        });

                        quote! {
                            stringify!(#variant_name) => {
                                let fields = variant_body.trim_matches(|c| c == '[' || c == ']').split(", ").peekable();

                                #(#deserialize_fields)*

                                Ok(Self::#variant_name(#(#field_values),*))
                            }
                        }
                    }
                    Fields::Unit => {
                        quote! {
                            stringify!(#variant_name) => Ok(Self::#variant_name),
                        }
                    }
                }
            });

            quote! {
                impl ::core::serialization::Deserializable for #name {
                    fn deserialize<D: ::core::serialization::Deserializer + ?Sized>(deserializer: &D, input: &str) -> Result<Self, String> {
                        let (variant_name, variant_body) = input.trim_matches(|c| c == '{' || c == '}')
                            .split_once(": ")
                            .ok_or_else(|| format!("Invalid enum format: {}", input))?;

                        match variant_name.trim_matches('"') {
                            #(#deserialize_variants),*,
                            _ => Err(format!("Unknown variant: {}", variant_name)),
                        }
                    }
                }
            }
        }
        _ => unimplemented!("Deserialize only supports structs and enums for now."),
    }
        .into()
}
