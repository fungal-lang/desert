extern crate proc_macro;

use proc_macro::TokenStream;
use quote::{quote, ToTokens};
use syn::{parse_macro_input, Data, DeriveInput, Fields, Variant};

// Macro to derive Serialize trait
#[proc_macro_derive(Serialize)]
pub fn serialize_derive(input: TokenStream) -> TokenStream {
    let ast = parse_macro_input!(input as DeriveInput);
    impl_serialize(&ast)
}

fn impl_serialize(ast: &DeriveInput) -> TokenStream {
    let name = &ast.ident;

    let serialize_impl = match &ast.data {
        Data::Struct(data_struct) => serialize_struct(name, data_struct),
        Data::Enum(data_enum) => serialize_enum(name, data_enum.variants.iter()),
        _ => unimplemented!("Serialize only supports structs and enums for now."),
    };

    serialize_impl.into()
}

// Serialize helper for struct
fn serialize_struct(name: &syn::Ident, data_struct: &syn::DataStruct) -> proc_macro2::TokenStream {
    match &data_struct.fields {
        Fields::Named(fields) => serialize_named_fields(name, &fields.named),
        Fields::Unnamed(fields) => serialize_unnamed_fields(name, &fields.unnamed),
        Fields::Unit => serialize_unit_struct(name),
    }
}

// Serialize helper for named fields
fn serialize_named_fields(
    name: &syn::Ident,
    fields: &syn::punctuated::Punctuated<syn::Field, syn::token::Comma>,
) -> proc_macro2::TokenStream {
    let serialize_fields = fields.iter().map(|field| {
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

// Serialize helper for unnamed fields
fn serialize_unnamed_fields(
    name: &syn::Ident,
    fields: &syn::punctuated::Punctuated<syn::Field, syn::token::Comma>,
) -> proc_macro2::TokenStream {
    let serialize_fields = fields.iter().enumerate().map(|(i, _)| {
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

// Serialize helper for unit structs
fn serialize_unit_struct(name: &syn::Ident) -> proc_macro2::TokenStream {
    quote! {
        impl ::core::serialization::Serializable for #name {
            fn serialize<S: ::core::serialization::Serializer + ?Sized>(&self, _: &S) -> String {
                format!("\"{}\"", stringify!(#name))
            }
        }
    }
}

// Serialize helper for enums
fn serialize_enum<'a>(name: &syn::Ident, variants: impl Iterator<Item=&'a Variant>) -> proc_macro2::TokenStream {
    let serialize_variants = variants.map(|variant| {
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
#[proc_macro_derive(Deserialize)]
pub fn deserialize_derive(input: TokenStream) -> TokenStream {
    let ast = parse_macro_input!(input as DeriveInput);
    impl_deserialize(&ast)
}

fn impl_deserialize(ast: &DeriveInput) -> TokenStream {
    let name = &ast.ident;

    let deserialize_impl = match &ast.data {
        Data::Struct(data_struct) => deserialize_struct(name, data_struct),
        Data::Enum(data_enum) => deserialize_enum(name, data_enum.variants.iter()),
        _ => unimplemented!("Deserialize only supports structs and enums for now."),
    };

    deserialize_impl.into()
}

// Deserialize helper for struct
fn deserialize_struct(
    name: &syn::Ident,
    data_struct: &syn::DataStruct,
) -> proc_macro2::TokenStream {
    match &data_struct.fields {
        Fields::Named(fields) => deserialize_named_fields(name, &fields.named),
        Fields::Unnamed(fields) => deserialize_unnamed_fields(name, &fields.unnamed),
        Fields::Unit => deserialize_unit_struct(name),
    }
}

// Deserialize helper for named fields (structs)
fn deserialize_named_fields(
    name: &syn::Ident,
    fields: &syn::punctuated::Punctuated<syn::Field, syn::token::Comma>,
) -> proc_macro2::TokenStream {
    let deserialize_fields = fields.iter().map(|field| {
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

    let field_names = fields.iter().map(|field| {
        let field_name = &field.ident;
        quote! { #field_name }
    });

    quote! {
        impl ::core::serialization::Deserializable for #name {
            fn deserialize<D: ::core::serialization::Deserializer + ?Sized>(deserializer: &D, input: &str) -> Result<Self, String> {
                let map: std::collections::HashMap<String, String> = input.trim_matches(|c| c == '{' || c == '}')
                    .split(", ")
                    .filter_map(|s| {
                        let parts: Vec<&str> = s.splitn(2, ": ").collect();
                        if parts.len() == 2 {
                            Some((
                                parts[0].trim_matches(|c| c == '"' || c == ' ').to_string(),
                                parts[1].trim().to_string(),
                            ))
                        } else {
                            None
                        }
                    })
                    .collect();

                #(#deserialize_fields)*

                Ok(#name { #(#field_names),* })
            }
        }
    }
}

// Deserialize helper for unnamed fields (tuple structs)
fn deserialize_unnamed_fields(
    name: &syn::Ident,
    fields: &syn::punctuated::Punctuated<syn::Field, syn::token::Comma>,
) -> proc_macro2::TokenStream {
    let num_fields = fields.len();
    let field_indices = (0..num_fields).map(syn::Index::from);

    let deserialize_fields = field_indices.clone().map(|index| {
        let field_type = &fields[index.index as usize].ty; // Convert `u32` to `usize`
        quote! {
            let field_#index: #field_type = {
                let value = values.get(#index.index as usize).ok_or_else(|| format!("Missing field at index {}", #index.index))?;
                deserializer.deserialize::<#field_type>(value.trim_matches('"'))
                    .map_err(|e| format!("Failed to deserialize field at index {}: {}", #index.index, e))?
            };
        }
    });

    let field_values = field_indices.map(|index| {
        quote! { field_#index }
    });

    quote! {
        impl ::core::serialization::Deserializable for #name {
            fn deserialize<D: ::core::serialization::Deserializer + ?Sized>(deserializer: &D, input: &str) -> Result<Self, String> {
                let values: Vec<&str> = input.trim_matches(|c| c == '[' || c == ']')
                    .split(", ")
                    .collect();

                if values.len() != #num_fields {
                    return Err(format!("Expected {} fields, found {}", #num_fields, values.len()));
                }

                #(#deserialize_fields)*

                Ok(#name(#(#field_values),*))
            }
        }
    }
}

// Deserialize helper for unit structs
fn deserialize_unit_struct(name: &syn::Ident) -> proc_macro2::TokenStream {
    quote! {
        impl ::core::serialization::Deserializable for #name {
            fn deserialize<D: ::core::serialization::Deserializer + ?Sized>(_: &D, input: &str) -> Result<Self, String> {
                if input.trim().trim_matches('"') == stringify!(#name) {
                    Ok(#name)
                } else {
                    Err(format!("Expected unit struct {}, found: {}", stringify!(#name), input))
                }
            }
        }
    }
}

// Deserialize helper for enums
fn deserialize_enum<'a>(
    name: &syn::Ident,
    variants: impl Iterator<Item=&'a Variant>,
) -> proc_macro2::TokenStream {
    let deserialize_variants = variants.map(|variant| {
        let variant_name = &variant.ident;
        let variant_name_str = variant_name.to_string();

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
                    #variant_name_str => {
                        let map: std::collections::HashMap<String, String> = variant_body.trim_matches(|c| c == '{' || c == '}')
                            .split(", ")
                            .filter_map(|s| {
                                let parts: Vec<&str> = s.splitn(2, ": ").collect();
                                if parts.len() == 2 {
                                    Some((
                                        parts[0].trim_matches(|c| c == '"' || c == ' ').to_string(),
                                        parts[1].trim().to_string(),
                                    ))
                                } else {
                                    None
                                }
                            })
                            .collect();

                        #(#deserialize_fields)*

                        Ok(Self::#variant_name { #(#field_names),* })
                    }
                }
            }
            Fields::Unnamed(fields) => {
                let num_fields = fields.unnamed.len();
                let field_indices = (0..num_fields).map(syn::Index::from);

                let deserialize_fields = field_indices.clone().map(|index| {
                    let field_type = &fields.unnamed[index.index as usize].ty; // Convert `u32` to `usize`
                    quote! {
                        let field_#index: #field_type = {
                            let value = values.get(#index.index as usize).ok_or_else(|| format!("Missing field at index {}", #index.index))?;
                            deserializer.deserialize::<#field_type>(value.trim_matches('"'))
                                .map_err(|e| format!("Failed to deserialize field at index {}: {}", #index.index, e))?
                        };
                    }
                });

                let field_values = field_indices.map(|index| {
                    quote! { field_#index }
                });

                quote! {
                    #variant_name_str => {
                        let values: Vec<&str> = variant_body.trim_matches(|c| c == '[' || c == ']')
                            .split(", ")
                            .collect();

                        if values.len() != #num_fields {
                            return Err(format!("Expected {} fields in variant {}, found {}", #num_fields, #variant_name_str, values.len()));
                        }

                        #(#deserialize_fields)*

                        Ok(Self::#variant_name(#(#field_values),*))
                    }
                }
            }
            Fields::Unit => {
                quote! {
                    #variant_name_str => Ok(Self::#variant_name),
                }
            }
        }
    });

    quote! {
        impl ::core::serialization::Deserializable for #name {
            fn deserialize<D: ::core::serialization::Deserializer + ?Sized>(deserializer: &D, input: &str) -> Result<Self, String> {
                let input = input.trim_matches(|c| c == '{' || c == '}').trim();

                let (variant_name, variant_body) = if let Some((name, body)) = input.split_once(": ") {
                    (name.trim_matches('"'), body)
                } else {
                    (input.trim_matches('"'), "")
                };

                match variant_name {
                    #(#deserialize_variants)*
                    _ => Err(format!("Unknown variant: {}", variant_name)),
                }
            }
        }
    }
}
