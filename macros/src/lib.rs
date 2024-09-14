extern crate proc_macro;
use proc_macro::TokenStream;
use quote::{format_ident, quote};
use syn::punctuated::Punctuated;
use syn::token::Comma;
use syn::{parse_macro_input, Data, DeriveInput, Field, Fields, Variant};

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

// Helper for serializing a struct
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
    fields: &Punctuated<Field, syn::token::Comma>,
) -> proc_macro2::TokenStream {
    let serialize_fields = fields.iter().map(serialize_named_field);

    // Ensure correct format with braces and proper concatenation
    quote! {
        impl ::core::serialization::Serializable for #name {
            fn serialize<S: ::core::serialization::Serializer + ?Sized>(&self, serializer: &S) -> String {
                let fields = vec![#(#serialize_fields),*].join(", ");
                format!("{{ {} }}", fields)
            }
        }
    }
}

// Serialize helper for unnamed fields
fn serialize_unnamed_fields(
    name: &syn::Ident,
    fields: &Punctuated<Field, syn::token::Comma>,
) -> proc_macro2::TokenStream {
    let serialize_fields = fields.iter().enumerate().map(serialize_unnamed_field);
    generate_serialize_impl(name, quote! { [#(#serialize_fields),*] }, false)
}

// Serialize helper for unit structs
fn serialize_unit_struct(name: &syn::Ident) -> proc_macro2::TokenStream {
    generate_serialize_impl(name, quote! { stringify!(#name) }, false)
}

// Serialize helper for enums
fn serialize_enum<'a>(
    name: &syn::Ident,
    variants: impl Iterator<Item = &'a Variant>,
) -> proc_macro2::TokenStream {
    let serialize_variants = variants.map(|variant| {
        let variant_name = &variant.ident;
        let variant_str = variant_name.to_string();

        match &variant.fields {
            Fields::Named(fields) => {
                let field_names = fields
                    .named
                    .iter()
                    .map(|field| field.ident.as_ref().unwrap());
                let serialize_fields = fields.named.iter().map(|field| {
                    let field_name = field.ident.as_ref().unwrap();
                    let field_name_str = field_name.to_string();
                    quote! {
                        format!(
                            "\"{}\": {}",
                            #field_name_str,
                            ::core::serialization::Serializable::serialize(#field_name, serializer)
                        )
                    }
                });
                quote! {
                    Self::#variant_name { #(#field_names),* } => {
                        let fields = vec![#(#serialize_fields),*].join(", ");
                        format!("{{ \"{}\": {{ {} }} }}", #variant_str, fields)
                    }
                }
            }

            Fields::Unnamed(fields) => {
                let field_indices = (0..fields.unnamed.len()).collect::<Vec<_>>();
                let field_bindings = field_indices.iter().map(|i| format_ident!("field{}", i));
                let serialize_fields = field_bindings.clone().map(|field_binding| {
                    quote! {
                        ::core::serialization::Serializable::serialize(&#field_binding, serializer)
                    }
                });
                quote! {
                    Self::#variant_name(#(#field_bindings),*) => {
                        let fields = vec![#(#serialize_fields),*].join(", ");
                        format!("{{ \"{}\": [{}] }}", #variant_str, fields)
                    }
                }
            }
            Fields::Unit => {
                quote! {
                    Self::#variant_name => {
                        format!("\"{}\"", #variant_str)
                    }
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

// Helper for generating serialization implementation
fn generate_serialize_impl(
    name: &syn::Ident,
    body: proc_macro2::TokenStream,
    is_named: bool,
) -> proc_macro2::TokenStream {
    let start_char = if is_named { '{' } else { '[' };
    let end_char = if is_named { '}' } else { ']' };
    quote! {
        impl ::core::serialization::Serializable for #name {
            fn serialize<S: ::core::serialization::Serializer + ?Sized>(&self, serializer: &S) -> String {
                let body = #body;
                format!("{}{}{}", #start_char, body, #end_char)
            }
        }
    }
}

// Serialize a single named field
fn serialize_named_field(field: &Field) -> proc_macro2::TokenStream {
    let field_name = field.ident.as_ref().unwrap();
    let field_name_str = field_name.to_string();
    quote! {
        format!(
            "\"{}\": {}",
            #field_name_str,
            ::core::serialization::Serializable::serialize(&self.#field_name, serializer)
        )
    }
}

// Serialize a single unnamed field
fn serialize_unnamed_field((i, _): (usize, &Field)) -> proc_macro2::TokenStream {
    let field_index = syn::Index::from(i);
    quote! {
        ::core::serialization::Serializable::serialize(&self.#field_index, serializer)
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

fn deserialize_named_field(field: &Field) -> proc_macro2::TokenStream {
    let field_name = field.ident.as_ref().unwrap();
    let field_name_str = field_name.to_string();
    let field_type = &field.ty;

    quote! {
        let #field_name: #field_type = {
            let value = map.get(#field_name_str)
                .ok_or_else(|| format!("Missing field: {}", #field_name_str))?;
            deserializer.deserialize(value.trim_matches('"'))
                .map_err(|e| format!("Failed to deserialize field {}: {}", #field_name_str, e))?
        };
    }
}


fn generate_deserialize_impl(
    name: &syn::Ident,
    deserialize_code: proc_macro2::TokenStream,
    field_initializers: proc_macro2::TokenStream,
    is_named: bool,
) -> proc_macro2::TokenStream {
    let (start_char, end_char) = if is_named { ('{', '}') } else { ('[', ']') };

    // Include parsing code directly
    let parse_map_code = if is_named {
        quote! {
        let map: std::collections::HashMap<String, String> = parse_str_to_map(input);
                }
    } else {
        quote! {}
    };

    let construct_self = if is_named {
        quote! { Ok(Self { #field_initializers }) }
    } else {
        quote! { Ok(Self(#field_initializers)) }
    };

    quote! {
        impl ::core::serialization::Deserializable for #name {
            fn deserialize<D: ::core::serialization::Deserializer + ?Sized>(
                deserializer: &D,
                input: &str,
            ) -> Result<Self, String> {
                let input = input.trim_matches(|c| c == #start_char || c == #end_char).trim();

                #parse_map_code

                #deserialize_code

                #construct_self
            }
        }
    }
}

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

fn deserialize_named_fields(
    name: &syn::Ident,
    fields: &Punctuated<Field, Comma>,
) -> proc_macro2::TokenStream {
    let deserialize_fields = fields.iter().map(deserialize_named_field);
    let field_names = fields.iter().map(|field| {
        let field_name = &field.ident;
        quote! { #field_name }
    });

    generate_deserialize_impl(
        name,
        quote! { #(#deserialize_fields)* },
        quote! { #(#field_names),* },
        true,
    )
}

fn deserialize_unnamed_fields(
    name: &syn::Ident,
    fields: &Punctuated<Field, Comma>,
) -> proc_macro2::TokenStream {
    let num_fields = fields.len();
    let deserialize_fields = (0..num_fields).map(|i| {
        let field_type = &fields[i].ty;
        let field_index = syn::Index::from(i);
        quote! {
            let field_#field_index: #field_type = deserializer.deserialize::<#field_type>(
                values[#field_index.index].trim_matches('"'),
            )?;
        }
    });
    let field_values = (0..num_fields).map(|i| {
        let field_index = syn::Index::from(i);
        quote! { field_#field_index }
    });

    quote! {
        impl ::core::serialization::Deserializable for #name {
            fn deserialize<D: ::core::serialization::Deserializer + ?Sized>(
                deserializer: &D,
                input: &str,
            ) -> Result<Self, String> {
                let input = input.trim_matches(|c| c == '[' || c == ']').trim();
                let values: Vec<&str> = input.split(", ").collect();

                if values.len() != #num_fields {
                    return Err(format!("Expected {} fields, found {}", #num_fields, values.len()));
                }

                #(#deserialize_fields)*

                Ok(Self(#(#field_values),*))
            }
        }
    }
}

fn deserialize_unnamed_field(index: usize, field_type: &syn::Type) -> proc_macro2::TokenStream {
    let field_index = syn::Index::from(index);
    quote! {
        let field_#field_index: #field_type = deserializer.deserialize::<#field_type>(values[#field_index].trim_matches('"'))?;
    }
}

fn deserialize_unit_struct(name: &syn::Ident) -> proc_macro2::TokenStream {
    quote! {
        impl ::core::serialization::Deserializable for #name {
            fn deserialize<D: ::core::serialization::Deserializer + ?Sized>(_: &D, _: &str) -> Result<Self, String> {
                Ok(Self)
            }
        }
    }
}

fn deserialize_enum<'a>(
    name: &syn::Ident,
    variants: impl Iterator<Item = &'a Variant>,
) -> proc_macro2::TokenStream {
    let deserialize_variants = variants.map(|variant| {
        let variant_name = &variant.ident;
        let variant_name_str = variant_name.to_string();

        match &variant.fields {
            Fields::Named(fields) => {
                let deserialize_fields = fields.named.iter().map(deserialize_named_field);
                let field_names = fields.named.iter().map(|field| {
                    let field_name = &field.ident;
                    quote! { #field_name }
                });

                quote! {
                    #variant_name_str => {
                        let input = variant_body.trim_matches(|c| c == '{' || c == '}').trim();
let map: std::collections::HashMap<String, String> = parse_str_to_map(input);

                        #(#deserialize_fields)*

                        Ok(Self::#variant_name { #(#field_names),* })
                    }
                }
            }
            Fields::Unnamed(fields) => {
                let num_fields = fields.unnamed.len();
                let deserialize_fields = (0..num_fields).map(|i| {
                    let field_type = &fields.unnamed[i].ty;
                    let field_index = syn::Index::from(i);
                    quote! {
                        let field_#field_index: #field_type = deserializer.deserialize::<#field_type>(
                            values[#field_index.index].trim_matches('"'),
                        )?;
                    }
                });
                let field_values = (0..num_fields).map(|i| {
                    let field_index = syn::Index::from(i);
                    quote! { field_#field_index }
                });

                quote! {
                    #variant_name_str => {
                        let input = variant_body.trim_matches(|c| c == '[' || c == ']').trim();
                        let values: Vec<&str> = input.split(", ").collect();

                        if values.len() != #num_fields {
                            return Err(format!("Expected {} fields, found {}", #num_fields, values.len()));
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
            fn deserialize<D: ::core::serialization::Deserializer + ?Sized>(
                deserializer: &D,
                input: &str,
            ) -> Result<Self, String> {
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
