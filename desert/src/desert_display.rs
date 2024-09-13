// desert/src/desert_display.rs

pub trait DesertDisplay {
    fn fmt(&self) -> String;
}

#[macro_export]
macro_rules! impl_desert_display_for_type {
    ($type:ty) => {
        impl DesertDisplay for $type {
            fn fmt(&self) -> String {
                ToString::to_string(self)
            }
        }
    };
}

impl DesertDisplay for String {
    fn fmt(&self) -> String {
        self.clone() // Clones the String and returns it
    }
}

// If you also need to handle &str (for flexibility):
impl DesertDisplay for &str {
    fn fmt(&self) -> String {
        self.to_string() // Converts &str to String
    }
}

#[macro_export]
macro_rules! impl_desert_display_for_enum {
    ($enum_name:ident, $($variant:ident),*) => {
        impl DesertDisplay for $enum_name {
            fn fmt(&self) -> String {
                match self {
                    // Handle each variant, including associated data
                    $(
                        Self::$variant(data) => format!("{}: {}", stringify!($variant), data),
                    )*
                }
            }
        }
    };
}

#[macro_export]
macro_rules! impl_desert_display_for_struct {
    ($struct_name:ident, { $($field:ident),* }) => {
        impl DesertDisplay for $struct_name {
            fn fmt(&self) -> String {
                let fields = [
                    $(
                        format!("{}: {}", stringify!($field), self.$field.fmt())
                    ),*
                ].join(", ");

                format!("{} {{ {} }}", stringify!($struct_name), fields)
            }
        }
    };
}

#[macro_export]
macro_rules! impl_desert_display_for_collection {
    ($type:ident<$item_type:ty>) => {
        impl DesertDisplay for $type<$item_type>
        where
            $item_type: DesertDisplay,
        {
            fn fmt(&self) -> String {
                let formatted_items = self
                    .iter()
                    .map(|item| item.fmt())
                    .collect::<Vec<String>>()
                    .join(", ");

                format!("[{}]", formatted_items)
            }
        }
    };
}

#[macro_export]
macro_rules! define_custom_desert_display_trait {
    ($trait_name:ident, $method_name:ident) => {
        pub trait $trait_name {
            fn $method_name(&self) -> String;
        }
    };
}

#[macro_export]
macro_rules! impl_custom_desert_display_trait {
    ($trait_name:ident, $method_name:ident, $type:ty) => {
        impl $trait_name for $type {
            fn $method_name(&self) -> String {
                self.to_string()
            }
        }
    };
}
