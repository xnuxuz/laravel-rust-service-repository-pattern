<p align="center"><a href="https://laravel.com" target="_blank"><img src="https://raw.githubusercontent.com/laravel/art/master/logo-lockup/5%20SVG/2%20CMYK/1%20Full%20Color/laravel-logolockup-cmyk-red.svg" width="400" alt="Laravel Logo"></a></p>

## About Laravel

Laravel for Rust is a full-stack web framework built for ambitious applications. We believe building software should be a productive, rewarding experience from day one. Laravel gives you everything you need out of the box by handling the foundational pieces of modern web development, such as:

- [Simple, fast routing engine](https://laravel.com/rust/docs/routing).
- Modern frontends in React or Vue with [Inertia](https://laravel.com/rust/docs/inertia).
- Expressive [request validation](https://laravel.com/rust/docs/validation).
- Multiple back-ends for [session](https://laravel.com/rust/docs/session) and [cache](https://laravel.com/rust/docs/cache) storage.
- Expressive, intuitive [database ORM](https://laravel.com/rust/docs/models).
- Database agnostic [schema migrations](https://laravel.com/rust/docs/migrations).
- [Robust background job processing](https://laravel.com/rust/docs/queues).
- [Concurrent task management](https://laravel.com/rust/docs/tasks).
- [Durable, fault-tolerant workflows](https://laravel.com/rust/docs/workflows).
- [Real-time event broadcasting](https://laravel.com/rust/docs/broadcasting).

Laravel is accessible, powerful, and provides tools required for large, robust applications.

## Learning Laravel

Laravel for Rust has extensive and thorough [documentation](https://laravel.com/rust/docs), making it a breeze to get started with the framework. If you're new to Laravel for Rust, start with the [installation guide](https://laravel.com/rust/docs/installation).

## CRUD & View Generator

This application includes two console commands for scaffolding resources without modifying the installed `laravel-rust` framework.

### Generate a complete CRUD

```shell
laravel make:crud Bootcamp bootcamps --useView \
  --field name:string \
  --field price:decimal \
  --field stock:integer \
  --field active:boolean \
  --field launch_at:timestamp?
```

Arguments:

- `MODEL` is the Rust model name, such as `Bootcamp` or `BlogPost`.
- `ENTITY` is the table or resource name, such as `bootcamps` or `blog_posts`.
- `--useView` generates Inertia + React pages and form routes. `--use-view` is also accepted.
- `--field NAME:TYPE` is repeatable. Add `?` to make a field nullable, for example `description:text?`.
- When `--field` is omitted, the generator creates a single `name:string` field.

Without `--useView`, the command generates a JSON CRUD backend only:

```shell
laravel make:crud Product products \
  --field name:string \
  --field price:decimal
```

Supported field types:

```text
string, varchar, text, integer, int, big_integer, bigint,
boolean, bool, decimal, float, double, date, timestamp, datetime,
uuid, ulid, email, password
```

The generator maps these types to Rust model fields, schema columns, input DTOs, validation rules, and React form controls. For example:

- `string` becomes `String` with `required` and `max_length(255)` validation.
- `email` becomes `String` with `required`, `email`, and `max_length(255)` validation.
- `password` becomes `PasswordHash` in the model and `Password` in the input.
- `decimal` becomes `laravel::numeric::Decimal` and a `NUMERIC`/`DECIMAL` column.
- `timestamp` becomes `laravel::time::Timestamp` and requires an RFC 3339 value.
- Nullable fields become `Option<T>` in Rust and `T | null` in TypeScript.

### Generated structure

```text
src/models/<model>.rs
src/inputs/<model>.rs
src/repositories/<model>.rs
src/services/<model>.rs
src/http/handlers/<resource>.rs
database/migrations/<timestamp>_create_<table>_table.rs
resources/js/pages/<Model>/{Index,Create,Edit,Show}.tsx  # with --useView
resources/js/pages/<Model>/types.ts                      # with --useView
```

The command also updates the relevant `mod.rs` files, `src/lib.rs`, and `src/routes/web.rs` idempotently.

The generated backend uses concrete layers for each resource:

```text
Handler -> Service -> Repository -> Model
```

Handlers stay thin, services own resource business logic, and repositories contain database operations. No repository trait or generic base class is generated.

With `--useView`, the following routes are registered:

```text
GET    /bootcamps
GET    /bootcamps/create
POST   /bootcamps
GET    /bootcamps/{bootcamp}
GET    /bootcamps/{bootcamp}/edit
PUT    /bootcamps/{bootcamp}
PATCH  /bootcamps/{bootcamp}
DELETE /bootcamps/{bootcamp}
```

Without `--useView`, only the JSON CRUD routes are registered; `create` and `edit` are omitted.

### Add views to an existing CRUD

If a resource was generated without views, add them later with:

```shell
laravel make:view products
```

`make:view` infers the model name and fields from the existing model and input files. It then:

- Generates the Inertia React pages and shared TypeScript type.
- Upgrades the generated JSON handler to Inertia responses.
- Adds the missing `create` and `edit` routes.
- Leaves the model, migration, repository, service, and input DTO unchanged.

Field definitions can be overridden when necessary:

```shell
laravel make:view products \
  --field name:string \
  --field price:decimal
```

For safety, `make:view` refuses to overwrite existing pages or a handler that has been customized manually. Restore the generated handler before running the command again.

### After generating a resource

Run the migration and build the frontend assets:

```shell
laravel migrate
npm run build
```

During frontend development, run `npm run dev`.

### Validation

```shell
cargo test make_crud
cargo test make_view
cargo clippy --all-targets
npm run types:check
npm run check
```

## Code of Conduct

In order to ensure that the Laravel community is welcoming to all, please review and abide by the [Code of Conduct](https://laravel.com/docs/contributions#code-of-conduct).

## Security Vulnerabilities

Please review [our security policy](https://github.com/laravel/rust/security/policy) on how to report security vulnerabilities.

## License

Laravel for Rust is open-sourced software licensed under the [MIT license](https://opensource.org/licenses/MIT).
