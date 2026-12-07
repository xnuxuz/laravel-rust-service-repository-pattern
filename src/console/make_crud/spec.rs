use std::collections::HashSet;

use laravel::str::Str;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::console) enum FieldType {
    String,
    Text,
    Integer,
    BigInteger,
    Boolean,
    Decimal,
    Float,
    Date,
    Timestamp,
    Uuid,
    Ulid,
    Email,
    Password,
}

impl FieldType {
    fn parse(value: &str) -> Result<Self, String> {
        match value {
            "string" | "varchar" => Ok(Self::String),
            "text" => Ok(Self::Text),
            "integer" | "int" => Ok(Self::Integer),
            "big_integer" | "bigint" => Ok(Self::BigInteger),
            "boolean" | "bool" => Ok(Self::Boolean),
            "decimal" => Ok(Self::Decimal),
            "float" | "double" => Ok(Self::Float),
            "date" => Ok(Self::Date),
            "timestamp" | "datetime" => Ok(Self::Timestamp),
            "uuid" => Ok(Self::Uuid),
            "ulid" => Ok(Self::Ulid),
            "email" => Ok(Self::Email),
            "password" => Ok(Self::Password),
            _ => Err(format!(
                "unsupported field type `{value}`; expected string, text, integer, big_integer, boolean, decimal, float, date, timestamp, uuid, ulid, email, or password"
            )),
        }
    }

    fn model_type(self) -> &'static str {
        match self {
            Self::String | Self::Text | Self::Email => "String",
            Self::Integer => "i32",
            Self::BigInteger => "i64",
            Self::Boolean => "bool",
            Self::Decimal => "Decimal",
            Self::Float => "f64",
            Self::Date => "Date",
            Self::Timestamp => "Timestamp",
            Self::Uuid => "Uuid",
            Self::Ulid => "Ulid",
            Self::Password => "PasswordHash",
        }
    }

    fn input_type(self) -> &'static str {
        if self == Self::Password {
            "Password"
        } else {
            self.model_type()
        }
    }

    pub(super) fn schema_call(self, name: &str) -> String {
        let name = rust_string(name);

        match self {
            Self::String | Self::Email | Self::Password => format!("table.string({name})"),
            Self::Text => format!("table.text({name})"),
            Self::Integer => format!("table.integer({name})"),
            Self::BigInteger => format!("table.big_integer({name})"),
            Self::Boolean => format!("table.boolean({name})"),
            Self::Decimal => format!("table.decimal({name}, 10, 2)"),
            Self::Float => format!("table.float({name})"),
            Self::Date => format!("table.date({name})"),
            Self::Timestamp => format!("table.timestamp({name})"),
            Self::Uuid => format!("table.uuid({name})"),
            Self::Ulid => format!("table.ulid({name})"),
        }
    }

    fn ts_type(self) -> &'static str {
        match self {
            Self::String
            | Self::Text
            | Self::Email
            | Self::Decimal
            | Self::Date
            | Self::Timestamp
            | Self::Uuid
            | Self::Ulid => "string",
            Self::Integer | Self::BigInteger | Self::Float => "number",
            Self::Boolean => "boolean",
            Self::Password => "never",
        }
    }
}

#[derive(Clone, Debug)]
pub(in crate::console) struct Field {
    pub name: String,
    pub kind: FieldType,
    pub optional: bool,
}

impl Field {
    pub fn ident(&self) -> String {
        rust_ident(&self.name)
    }

    pub fn label(&self) -> String {
        self.name.headline()
    }

    pub fn model_type(&self) -> String {
        wrap_option(self.kind.model_type(), self.optional)
    }

    pub fn input_type(&self, update: bool) -> String {
        if !update {
            return wrap_option(self.kind.input_type(), self.optional);
        }

        if self.kind == FieldType::Password {
            return "Sometimes<Option<Password>>".to_owned();
        }

        if self.optional {
            format!("Sometimes<Option<{}>>", self.kind.input_type())
        } else {
            format!("Sometimes<{}>", self.kind.input_type())
        }
    }

    pub fn validation_rules(&self, update: bool) -> Vec<String> {
        if update && self.kind == FieldType::Password {
            return vec!["password".to_owned()];
        }

        let mut rules = Vec::new();

        if !self.optional {
            rules.push("required".to_owned());
        }

        match self.kind {
            FieldType::String => rules.push("max_length(255)".to_owned()),
            FieldType::Email => {
                rules.push("email".to_owned());
                rules.push("max_length(255)".to_owned());
            }
            FieldType::Password => rules.push("password".to_owned()),
            FieldType::Date => rules.push("date".to_owned()),
            FieldType::Timestamp => rules.push("datetime".to_owned()),
            FieldType::Text
            | FieldType::Integer
            | FieldType::BigInteger
            | FieldType::Boolean
            | FieldType::Decimal
            | FieldType::Float
            | FieldType::Uuid
            | FieldType::Ulid => {}
        }

        rules
    }

    pub fn ts_type(&self) -> String {
        if self.optional {
            format!("{} | null", self.kind.ts_type())
        } else {
            self.kind.ts_type().to_owned()
        }
    }
}

#[derive(Debug)]
pub(in crate::console) struct CrudSpec {
    pub model: String,
    pub model_module: String,
    pub table: String,
    pub handler_module: String,
    pub route: String,
    pub parameter: String,
    pub label: String,
    pub plural_label: String,
    pub use_view: bool,
    pub fields: Vec<Field>,
}

impl CrudSpec {
    pub fn parse(model: &str, entity: &str, field_specs: &[String], use_view: bool) -> Result<Self, String> {
        let model_module = normalize_identifier(model, "model name")?;
        let model = model_module.studly();
        let entity_module = normalize_identifier(entity, "entity name")?;
        let table = entity_module.plural();
        let parameter = table.singular();
        let route = format!("/{table}");

        if parameter.is_empty() {
            return Err("could not determine a singular route parameter from the entity name".to_owned());
        }

        let raw_fields = if field_specs.is_empty() {
            vec!["name:string".to_owned()]
        } else {
            field_specs.to_vec()
        };

        let mut fields = Vec::new();
        let mut names = HashSet::new();

        for raw_field in raw_fields {
            let (name, field_type) = raw_field
                .split_once(':')
                .ok_or_else(|| format!("invalid field `{raw_field}`; expected NAME:TYPE or NAME:TYPE?"))?;
            let name = normalize_identifier(name.trim(), "field name")?;

            if matches!(name.as_str(), "id" | "created_at" | "updated_at") {
                return Err(format!(
                    "field `{name}` is generated automatically; choose a different field name"
                ));
            }

            if !names.insert(name.clone()) {
                return Err(format!("duplicate field `{name}`"));
            }

            let field_type = field_type.trim();
            let optional = field_type.ends_with('?');
            let field_type = if optional {
                field_type.trim_end_matches('?')
            } else {
                field_type
            };

            if field_type.is_empty() {
                return Err(format!("field `{name}` is missing its type"));
            }

            let kind = FieldType::parse(field_type).map_err(|error| format!("field `{name}`: {error}"))?;

            fields.push(Field { name, kind, optional });
        }

        Ok(Self {
            label: model.clone(),
            plural_label: table.studly(),
            model,
            model_module,
            handler_module: table.clone(),
            route,
            table,
            parameter,
            use_view,
            fields,
        })
    }

    pub fn visible_fields(&self) -> impl Iterator<Item = &Field> {
        self.fields.iter().filter(|field| field.kind != FieldType::Password)
    }
}

pub(in crate::console) fn normalize_identifier(value: &str, description: &str) -> Result<String, String> {
    let normalized = value.trim().snake();

    if normalized.is_empty()
        || !normalized.as_bytes()[0].is_ascii_alphabetic()
        || !normalized
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
    {
        return Err(format!(
            "invalid {description} `{value}`; use letters, numbers, and underscores"
        ));
    }

    Ok(normalized)
}

fn wrap_option(ty: &str, optional: bool) -> String {
    if optional {
        format!("Option<{ty}>")
    } else {
        ty.to_owned()
    }
}

pub(super) fn rust_ident(value: &str) -> String {
    const KEYWORDS: &[&str] = &[
        "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern", "false", "fn",
        "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return", "self",
        "Self", "static", "struct", "super", "trait", "true", "type", "unsafe", "use", "where", "while", "abstract",
        "become", "box", "do", "final", "macro", "override", "priv", "typeof", "unsized", "virtual", "yield", "try",
        "gen",
    ];

    if KEYWORDS.contains(&value) {
        format!("r#{value}")
    } else {
        value.to_owned()
    }
}

pub(super) fn rust_string(value: &str) -> String {
    format!("{value:?}")
}
