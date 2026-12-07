use super::spec::{CrudSpec, Field, FieldType};

pub(super) fn render_pages(spec: &CrudSpec) -> Vec<(String, String)> {
    let directory = format!("resources/js/pages/{}", spec.model);

    vec![
        (format!("{directory}/types.ts"), render_types(spec)),
        (format!("{directory}/Index.tsx"), render_index(spec)),
        (format!("{directory}/Create.tsx"), render_form(spec, false)),
        (format!("{directory}/Edit.tsx"), render_form(spec, true)),
        (format!("{directory}/Show.tsx"), render_show(spec)),
    ]
}

fn render_types(spec: &CrudSpec) -> String {
    let mut output = String::new();

    output.push_str(&format!("export type {} = {{\n", spec.model));
    output.push_str("    id: number;\n");

    for field in spec.visible_fields() {
        output.push_str(&format!("    {}: {};\n", field.name, field.ts_type()));
    }

    output.push_str("    created_at: string;\n");
    output.push_str("    updated_at: string;\n");
    output.push_str("};\n");

    output
}

fn render_index(spec: &CrudSpec) -> String {
    let mut output = String::new();

    output.push_str("import { Link } from '@inertiajs/react';\n\n");
    output.push_str(&format!("import type {{ {} }} from './types';\n\n", spec.model));
    output.push_str(&format!("interface Props {{\n    items: {}[];\n}}\n\n", spec.model));
    output.push_str("export default function Index({ items }: Props) {\n");
    output.push_str("    return (\n");
    output.push_str("        <main className=\"mx-auto w-full max-w-5xl px-6 py-10\">\n");
    output.push_str("            <div className=\"mb-8 flex items-center justify-between gap-4\">\n");
    output.push_str("                <div>\n");
    output.push_str(&format!(
        "                    <h1 className=\"text-2xl font-semibold text-zinc-900\">{}</h1>\n",
        spec.plural_label
    ));
    output.push_str(&format!(
        "                    <p className=\"mt-1 text-sm text-zinc-500\">Manage your {}.</p>\n",
        spec.table.replace('_', " ")
    ));
    output.push_str("                </div>\n");
    output.push_str(&format!(
        "                <Link\n                    href=\"{}/create\"\n                    className=\"rounded-lg bg-zinc-900 px-4 py-2 text-sm font-medium text-white transition hover:bg-zinc-700\"\n                >\n                    New {}\n                </Link>\n",
        spec.route, spec.label
    ));
    output.push_str("            </div>\n\n");
    output.push_str("            <div className=\"overflow-hidden rounded-xl border border-zinc-200 bg-white\">\n");
    output.push_str("                <table className=\"min-w-full divide-y divide-zinc-200\">\n");
    output.push_str("                    <thead className=\"bg-zinc-50 text-left text-xs font-semibold uppercase tracking-wide text-zinc-500\">\n");
    output.push_str("                        <tr>\n");
    output.push_str("                            <th className=\"px-4 py-3\">ID</th>\n");

    for field in spec.visible_fields() {
        output.push_str(&format!(
            "                            <th className=\"px-4 py-3\">{}</th>\n",
            field.label()
        ));
    }

    output.push_str("                            <th className=\"px-4 py-3 text-right\">Actions</th>\n");
    output.push_str("                        </tr>\n");
    output.push_str("                    </thead>\n");
    output.push_str("                    <tbody className=\"divide-y divide-zinc-100 text-sm text-zinc-700\">\n");
    output.push_str("                        {items.map((item) => (\n");
    output.push_str("                            <tr key={item.id} className=\"hover:bg-zinc-50\">\n");
    output.push_str(
        "                                <td className=\"px-4 py-3 font-medium text-zinc-900\">#{item.id}</td>\n",
    );

    for field in spec.visible_fields() {
        output.push_str(&format!(
            "                                <td className=\"px-4 py-3\">{{{}}}</td>\n",
            display_expression(field)
        ));
    }

    output.push_str(&format!(
        "                                <td className=\"px-4 py-3\">\n                                    <div className=\"flex justify-end gap-3\">\n                                        <Link\n                                            href={{`{}/${{item.id}}`}}\n                                            className=\"font-medium text-zinc-900 hover:underline\"\n                                        >\n                                            Show\n                                        </Link>\n                                        <Link\n                                            href={{`{}/${{item.id}}/edit`}}\n                                            className=\"font-medium text-zinc-900 hover:underline\"\n                                        >\n                                            Edit\n                                        </Link>\n                                    </div>\n                                </td>\n",
        spec.route, spec.route
    ));
    output.push_str("                            </tr>\n");
    output.push_str("                        ))}\n");
    output.push_str("                    </tbody>\n");
    output.push_str("                </table>\n");
    output.push_str(&format!(
        "                {{items.length === 0 && <p className=\"px-4 py-8 text-center text-sm text-zinc-500\">No {} yet.</p>}}\n",
        spec.plural_label.to_lowercase()
    ));
    output.push_str("            </div>\n");
    output.push_str("        </main>\n");
    output.push_str("    );\n");
    output.push_str("}\n");

    output
}

fn render_form(spec: &CrudSpec, edit: bool) -> String {
    let mut output = String::new();

    if edit {
        output.push_str("import { Form, Link } from '@inertiajs/react';\n\n");
        output.push_str(&format!("import type {{ {} }} from './types';\n\n", spec.model));
        output.push_str(&format!("interface Props {{\n    item: {};\n}}\n\n", spec.model));
        output.push_str("export default function Edit({ item }: Props) {\n");
    } else {
        output.push_str("import { Form } from '@inertiajs/react';\n\n");
        output.push_str("export default function Create() {\n");
    }

    output.push_str("    return (\n");
    output.push_str("        <main className=\"mx-auto w-full max-w-2xl px-6 py-10\">\n");
    output.push_str("            <div className=\"mb-8\">\n");
    output.push_str(&format!(
        "                <h1 className=\"text-2xl font-semibold text-zinc-900\">{} {}</h1>\n",
        if edit { "Edit" } else { "New" },
        spec.label
    ));
    output.push_str("            </div>\n\n");

    if edit {
        output.push_str(&format!(
            "            <Form\n                action={{`{}/${{item.id}}`}}\n                method=\"patch\"\n                className=\"space-y-5 rounded-xl border border-zinc-200 bg-white p-6\"\n            >\n",
            spec.route
        ));
    } else {
        let opening = format!(
            "            <Form action=\"{}\" method=\"post\" className=\"space-y-5 rounded-xl border border-zinc-200 bg-white p-6\">",
            spec.route
        );
        if opening.len() <= 120 {
            output.push_str(&opening);
            output.push('\n');
        } else {
            output.push_str(&format!(
                "            <Form\n                action=\"{}\"\n                method=\"post\"\n                className=\"space-y-5 rounded-xl border border-zinc-200 bg-white p-6\"\n            >\n",
                spec.route
            ));
        }
    }

    output.push_str("                {({ errors, processing }) => (\n");
    output.push_str("                    <>\n");

    for field in &spec.fields {
        render_form_field(&mut output, field, edit);
    }

    output.push_str("                        <div className=\"flex items-center gap-3 pt-2\">\n");
    output.push_str("                            <button\n");
    output.push_str("                                type=\"submit\"\n");
    output.push_str("                                disabled={processing}\n");
    output.push_str("                                className=\"rounded-lg bg-zinc-900 px-4 py-2 text-sm font-medium text-white transition hover:bg-zinc-700 disabled:opacity-50\"\n");
    output.push_str("                            >\n");
    output.push_str(&format!(
        "                                {}\n",
        if edit { "Save changes" } else { "Create" }
    ));
    output.push_str("                            </button>\n");

    if edit {
        output.push_str(&format!(
            "                            <Link href=\"{}\" className=\"text-sm font-medium text-zinc-500 hover:text-zinc-900\">\n                                Cancel\n                            </Link>\n",
            spec.route
        ));
    }

    output.push_str("                        </div>\n");
    output.push_str("                    </>\n");
    output.push_str("                )}\n");
    output.push_str("            </Form>\n");
    output.push_str("        </main>\n");
    output.push_str("    );\n");
    output.push_str("}\n");

    output
}

fn render_form_field(output: &mut String, field: &Field, edit: bool) {
    let ident = &field.name;
    let label = field.label();
    let required = !field.optional && field.kind != FieldType::Boolean && !(edit && field.kind == FieldType::Password);
    let class = "block w-full rounded-lg border border-zinc-300 px-3 py-2 text-sm text-zinc-900 outline-none transition focus:border-zinc-900 focus:ring-2 focus:ring-zinc-900/10";

    output.push_str("                        <div key=\"");
    output.push_str(ident);
    output.push_str("\">\n");

    if field.kind == FieldType::Boolean {
        output.push_str("                            <label className=\"flex items-center gap-3 text-sm font-medium text-zinc-700\">\n");
        output.push_str("                                <input\n");
        output.push_str(&format!("                                    id=\"{ident}\"\n"));
        output.push_str(&format!("                                    name=\"{ident}\"\n"));
        output.push_str("                                    type=\"checkbox\"\n");
        if edit {
            output.push_str(&format!(
                "                                    defaultChecked={{Boolean(item.{ident})}}\n"
            ));
        }
        output.push_str("                                    className=\"size-4 rounded border-zinc-300\"\n");
        output.push_str("                                />\n");
        output.push_str(&format!("                                <span>{label}</span>\n"));
        output.push_str("                            </label>\n");
    } else {
        output.push_str(&format!(
            "                            <label htmlFor=\"{ident}\" className=\"mb-1.5 block text-sm font-medium text-zinc-700\">\n                                {label}\n                            </label>\n"
        ));
        if field.kind == FieldType::Text {
            output.push_str(&format!(
                "                            <textarea\n                                id=\"{ident}\"\n                                name=\"{ident}\"\n                                rows={{4}}\n"
            ));
            if required {
                output.push_str("                                required\n");
            }
            if edit {
                output.push_str(&format!(
                    "                                defaultValue={{String(item.{ident} ?? '')}}\n"
                ));
            }
            output.push_str(&format!("                                className=\"{class}\"\n"));
            output.push_str("                            />\n");
        } else {
            output.push_str(&format!(
                "                            <input\n                                id=\"{ident}\"\n                                name=\"{ident}\"\n"
            ));
            output.push_str(&format!(
                "                                type=\"{}\"\n",
                input_type(field.kind)
            ));

            if let Some(step) = input_step(field.kind) {
                output.push_str(&format!("                                step=\"{step}\"\n"));
            }

            if required {
                output.push_str("                                required\n");
            }

            if edit && field.kind != FieldType::Password {
                output.push_str(&format!(
                    "                                defaultValue={{String(item.{ident} ?? '')}}\n"
                ));
            }

            if let Some(placeholder) = input_placeholder(field, edit) {
                output.push_str(&format!(
                    "                                placeholder=\"{placeholder}\"\n"
                ));
            }

            if let Some(autocomplete) = input_autocomplete(field.kind) {
                output.push_str(&format!(
                    "                                autoComplete=\"{autocomplete}\"\n"
                ));
            }

            output.push_str(&format!("                                className=\"{class}\"\n"));
            output.push_str("                            />\n");
        }
    }

    output.push_str(&format!(
        "                            {{errors.{ident} && <p className=\"mt-1.5 text-sm text-red-600\">{{errors.{ident}}}</p>}}\n"
    ));
    output.push_str("                        </div>\n");
}

fn render_show(spec: &CrudSpec) -> String {
    let mut output = String::new();

    output.push_str("import { Link, useForm } from '@inertiajs/react';\n\n");
    output.push_str(&format!("import type {{ {} }} from './types';\n\n", spec.model));
    output.push_str(&format!("interface Props {{\n    item: {};\n}}\n\n", spec.model));
    output.push_str("export default function Show({ item }: Props) {\n");
    output.push_str("    const form = useForm<Record<string, never>>({});\n\n");
    output.push_str("    const destroy = () => {\n");
    output.push_str(&format!(
        "        if (window.confirm('Delete this {}?')) {{\n",
        spec.label
    ));
    output.push_str(&format!("            form.delete(`{}/${{item.id}}`);\n", spec.route));
    output.push_str("        }\n");
    output.push_str("    };\n\n");
    output.push_str("    return (\n");
    output.push_str("        <main className=\"mx-auto w-full max-w-3xl px-6 py-10\">\n");
    output.push_str("            <div className=\"mb-8 flex items-center justify-between gap-4\">\n");
    output.push_str(&format!(
        "                <h1 className=\"text-2xl font-semibold text-zinc-900\">{}</h1>\n",
        spec.label
    ));
    output.push_str(&format!(
        "                <Link href=\"{}\" className=\"text-sm font-medium text-zinc-500 hover:text-zinc-900\">\n                    Back\n                </Link>\n",
        spec.route
    ));
    output.push_str("            </div>\n\n");
    output.push_str(
        "            <dl className=\"divide-y divide-zinc-200 rounded-xl border border-zinc-200 bg-white px-6\">\n",
    );

    for field in spec.visible_fields() {
        output.push_str("                <div className=\"grid gap-1 py-4 sm:grid-cols-3\">\n");
        output.push_str(&format!(
            "                    <dt className=\"text-sm font-medium text-zinc-500\">{}</dt>\n",
            field.label()
        ));
        output.push_str(&format!(
            "                    <dd className=\"text-sm text-zinc-900\">{{{}}}</dd>\n",
            display_expression(field)
        ));
        output.push_str("                </div>\n");
    }

    output.push_str("                <div className=\"grid gap-1 py-4 sm:grid-cols-3\">\n");
    output.push_str("                    <dt className=\"text-sm font-medium text-zinc-500\">Created At</dt>\n");
    output.push_str("                    <dd className=\"text-sm text-zinc-900\">{item.created_at}</dd>\n");
    output.push_str("                </div>\n");
    output.push_str("                <div className=\"grid gap-1 py-4 sm:grid-cols-3\">\n");
    output.push_str("                    <dt className=\"text-sm font-medium text-zinc-500\">Updated At</dt>\n");
    output.push_str("                    <dd className=\"text-sm text-zinc-900\">{item.updated_at}</dd>\n");
    output.push_str("                </div>\n");
    output.push_str("            </dl>\n\n");
    output.push_str("            <div className=\"mt-6 flex items-center gap-3\">\n");
    output.push_str(&format!(
        "                <Link\n                    href={{`{}/${{item.id}}/edit`}}\n                    className=\"rounded-lg bg-zinc-900 px-4 py-2 text-sm font-medium text-white transition hover:bg-zinc-700\"\n                >\n                    Edit\n                </Link>\n",
        spec.route
    ));
    output.push_str("                <button\n");
    output.push_str("                    type=\"button\"\n");
    output.push_str("                    onClick={destroy}\n");
    output.push_str("                    disabled={form.processing}\n");
    output.push_str("                    className=\"rounded-lg border border-red-200 px-4 py-2 text-sm font-medium text-red-600 transition hover:bg-red-50 disabled:opacity-50\"\n");
    output.push_str("                >\n");
    output.push_str("                    Delete\n");
    output.push_str("                </button>\n");
    output.push_str("            </div>\n");
    output.push_str("        </main>\n");
    output.push_str("    );\n");
    output.push_str("}\n");

    output
}

fn input_type(kind: FieldType) -> &'static str {
    match kind {
        FieldType::Email => "email",
        FieldType::Password => "password",
        FieldType::Integer | FieldType::BigInteger | FieldType::Decimal | FieldType::Float => "number",
        FieldType::Date => "date",
        FieldType::Timestamp => "text",
        _ => "text",
    }
}

fn input_step(kind: FieldType) -> Option<&'static str> {
    match kind {
        FieldType::Integer | FieldType::BigInteger => Some("1"),
        FieldType::Decimal => Some("0.01"),
        FieldType::Float => Some("any"),
        _ => None,
    }
}

fn input_placeholder(field: &Field, edit: bool) -> Option<String> {
    match field.kind {
        FieldType::Timestamp => Some("2026-12-07T12:00:00Z".to_owned()),
        FieldType::Uuid => Some("0197f6a0-1234-7abc-8def-1234567890ab".to_owned()),
        FieldType::Ulid => Some("01K9QY7M8N4P2R6T0V3W5X9Z1A".to_owned()),
        FieldType::Password if edit => Some(
            if field.optional {
                "Leave blank to clear the current password."
            } else {
                "Leave blank to keep the current password."
            }
            .to_owned(),
        ),
        _ => None,
    }
}

fn input_autocomplete(kind: FieldType) -> Option<&'static str> {
    match kind {
        FieldType::Email => Some("email"),
        FieldType::Password => Some("new-password"),
        _ => None,
    }
}

fn display_expression(field: &Field) -> String {
    let access = format!("item.{}", field.name);

    if field.kind == FieldType::Boolean {
        if field.optional {
            format!("{access} === null ? '—' : {access} ? 'Yes' : 'No'")
        } else {
            format!("{access} ? 'Yes' : 'No'")
        }
    } else if field.optional {
        format!("{access} ?? '—'")
    } else {
        access
    }
}
