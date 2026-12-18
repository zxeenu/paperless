use proc_macro::TokenStream;
use quote::quote;
use syn::{Fields, ImplItemFn, ItemImpl, ItemStruct, Type, parse_quote};

/// Adds optimistic concurrency support to a model.
///
/// Applied to a struct, this:
/// - Validates that the struct has a `version: i64` field and a primary key (`#[key]` or `id`).
/// - Generates its `Versioned` implementation.
/// - Generates `versioned_update()`, a compare-and-swap update. It only changes the row if its
///   stored version still matches this model's version, and it increments the version in the
///   same statement. Await it to get the number of rows changed: `0` means someone else changed
///   the row first.
///
/// Applied to a `Hooks` implementation, this:
/// - Injects an `updating()` hook that rejects `update!` and `model.update()`, so every write
///   goes through `versioned_update()`. Bulk query updates skip hooks; the table's
///   `require_version_increment` trigger rejects those unless they increment `version`.
#[proc_macro_attribute]
pub fn versioned(args: TokenStream, input: TokenStream) -> TokenStream {
    if !args.is_empty() {
        return syn::Error::new(proc_macro2::Span::call_site(), "`versioned` does not accept arguments")
            .to_compile_error()
            .into();
    }

    let input = proc_macro2::TokenStream::from(input);

    match syn::parse2::<ItemStruct>(input.clone()) {
        Ok(item) => versioned_struct(item),
        Err(_) => match syn::parse2::<ItemImpl>(input) {
            Ok(item) => versioned_hooks(item),
            Err(error) => error.to_compile_error().into(),
        },
    }
}

/// Adds tenant ownership support to a model.
///
/// Applied to a struct, this:
/// - Validates that the struct has a `tenant_id: Uuid` field.
/// - Generates its `TenantOwned` implementation.
/// - Generates `scoped(tenant_id)`, a query already filtered to one organization, and
///   `unscoped()`, the deliberately named way around it. `clippy.toml` forbids the model's own
///   `query()`, `find()` and the like, so every read says which of the two it is.
#[proc_macro_attribute]
pub fn tenant_owned(args: TokenStream, input: TokenStream) -> TokenStream {
    if !args.is_empty() {
        return syn::Error::new(
            proc_macro2::Span::call_site(),
            "`tenant_owned` does not accept arguments",
        )
        .to_compile_error()
        .into();
    }

    let item = syn::parse_macro_input!(input as ItemStruct);

    tenant_owned_struct(item)
}

fn versioned_struct(item: ItemStruct) -> TokenStream {
    let name = &item.ident;

    if let Err(error) = validate_version_field(&item) {
        return error.to_compile_error().into();
    }

    let key = match key_field(&item) {
        Ok(key) => key,
        Err(error) => return error.to_compile_error().into(),
    };

    let (impl_generics, ty_generics, where_clause) = item.generics.split_for_impl();

    quote! {
        #item

        impl #impl_generics crate::models::Versioned
            for #name #ty_generics #where_clause
        {
            fn version(&self) -> i64 {
                self.version
            }
        }

        impl #impl_generics #name #ty_generics #where_clause {
            /// Starts an update that only applies if the row is still at this model's version.
            ///
            /// Chain column setters, then await it for the number of rows changed. `0` means the
            /// row was changed by someone else since this model was loaded (or no longer exists).
            /// The version is incremented in the same statement. Hooks do not run.
            #[allow(clippy::clone_on_copy)]
            pub fn versioned_update(&self) -> <Self as ::laravel::model::Model>::MassUpdate {
                Self::query()
                    .filter(Self::#key.eq(self.#key.clone()) & Self::version.eq(self.version))
                    .update()
                    .version(self.version + 1)
            }
        }
    }
    .into()
}

/// The model's primary key field: the one marked `#[key]`, otherwise `id`.
fn key_field(item: &ItemStruct) -> syn::Result<syn::Ident> {
    let Fields::Named(fields) = &item.fields else {
        return Err(syn::Error::new_spanned(
            item,
            "`#[versioned]` requires a struct with named fields",
        ));
    };

    let marked = fields
        .named
        .iter()
        .find(|field| field.attrs.iter().any(|attr| attr.path().is_ident("key")));

    let id = || {
        fields
            .named
            .iter()
            .find(|field| field.ident.as_ref().is_some_and(|ident| ident == "id"))
    };

    marked.or_else(id).and_then(|field| field.ident.clone()).ok_or_else(|| {
        syn::Error::new_spanned(item, "`#[versioned]` requires an `id` field or a field marked `#[key]`")
    })
}

fn tenant_owned_struct(item: ItemStruct) -> TokenStream {
    let name = &item.ident;

    if let Err(error) = validate_tenant_id_field(&item) {
        return error.to_compile_error().into();
    }

    let (impl_generics, ty_generics, where_clause) = item.generics.split_for_impl();
    let vis = &item.vis;
    let module = quote::format_ident!("__tenant_owned_{}", snake_case(&name.to_string()));

    // `#[model]` writes `find()`, `all()` and the like on top of `query()`, which `clippy.toml`
    // forbids for tenant-owned models. Lint levels follow where code sits, so the model and
    // everything generated for it live in a module that allows them, re-exported as if they
    // were declared here; the code written by hand around it keeps the lint.
    quote! {
        #[allow(clippy::disallowed_methods)]
        #[doc(hidden)]
        mod #module {
            #[allow(unused_imports)]
            use super::*;

            #item

            impl #impl_generics crate::models::TenantOwned
            for #name #ty_generics #where_clause
        {
            fn tenant_id(&self) -> ::laravel::db::sqlx::types::uuid::Uuid {
                self.tenant_id
            }
        }

        impl #impl_generics #name #ty_generics #where_clause {
            /// Starts a query of this organization's rows only.
            pub fn scoped(
                tenant_id: ::laravel::db::sqlx::types::uuid::Uuid,
            ) -> ::laravel::db::Builder<Self> {
                Self::query().filter(Self::tenant_id.eq(tenant_id))
            }

            /// Starts a query of every organization's rows. Only for code that works across
            /// organizations (platform pages, jobs over every organization), code that has only
            /// an id to start from and checks what it loads, and tests. Say why where it's used.
            pub fn unscoped() -> ::laravel::db::Builder<Self> {
                Self::query()
            }
        }
        }

        #[allow(unused_imports)]
        #vis use self::#module::*;
    }
    .into()
}

fn snake_case(name: &str) -> String {
    let mut snake = String::new();
    for (index, character) in name.chars().enumerate() {
        if character.is_uppercase() && index > 0 {
            snake.push('_');
        }
        snake.extend(character.to_lowercase());
    }
    snake
}

fn validate_version_field(item: &ItemStruct) -> syn::Result<()> {
    let Fields::Named(fields) = &item.fields else {
        return Err(syn::Error::new_spanned(
            item,
            "`#[versioned]` requires a struct with named fields",
        ));
    };

    let field = fields
        .named
        .iter()
        .find(|field| field.ident.as_ref().is_some_and(|ident| ident == "version"))
        .ok_or_else(|| syn::Error::new_spanned(item, "`#[versioned]` requires a field named `version`"))?;

    let Type::Path(ty) = &field.ty else {
        return Err(syn::Error::new_spanned(&field.ty, "`version` must have type `i64`"));
    };

    if ty.qself.is_some() || ty.path.segments.len() != 1 || ty.path.segments[0].ident != "i64" {
        return Err(syn::Error::new_spanned(&field.ty, "`version` must have type `i64`"));
    }

    Ok(())
}

fn validate_tenant_id_field(item: &ItemStruct) -> syn::Result<()> {
    let Fields::Named(fields) = &item.fields else {
        return Err(syn::Error::new_spanned(
            item,
            "`#[tenant_owned]` requires a struct with named fields",
        ));
    };

    let field = fields
        .named
        .iter()
        .find(|field| field.ident.as_ref().is_some_and(|ident| ident == "tenant_id"))
        .ok_or_else(|| syn::Error::new_spanned(item, "`#[tenant_owned]` requires a field named `tenant_id`"))?;

    let Type::Path(ty) = &field.ty else {
        return Err(syn::Error::new_spanned(&field.ty, "`tenant_id` must have type `Uuid`"));
    };

    let is_uuid =
        ty.qself.is_none()
            && ty.path.segments.last().is_some_and(|segment| {
                segment.ident == "Uuid" && matches!(segment.arguments, syn::PathArguments::None)
            });

    if !is_uuid {
        return Err(syn::Error::new_spanned(&field.ty, "`tenant_id` must have type `Uuid`"));
    }

    Ok(())
}

fn versioned_hooks(mut item: ItemImpl) -> TokenStream {
    let Some((_, trait_path, _)) = &item.trait_ else {
        return syn::Error::new_spanned(
            &item,
            "`#[versioned]` on an implementation requires `impl Hooks for Model`",
        )
        .to_compile_error()
        .into();
    };

    let is_hooks = trait_path
        .segments
        .last()
        .is_some_and(|segment| segment.ident == "Hooks");

    if !is_hooks {
        return syn::Error::new_spanned(
            trait_path,
            "`#[versioned]` can only be applied to a `Hooks` implementation",
        )
        .to_compile_error()
        .into();
    }

    if let Some(method) = item.items.iter().find_map(|item| {
        if let syn::ImplItem::Fn(method) = item {
            (method.sig.ident == "updating").then_some(&method.sig.ident)
        } else {
            None
        }
    }) {
        return syn::Error::new_spanned(
            method,
            "`updating()` is generated by `#[versioned]` and must not be implemented manually",
        )
        .to_compile_error()
        .into();
    }

    let model = &item.self_ty;
    let message = format!(
        "`{}` is versioned: write it with `versioned_update()`, not `update!`",
        quote!(#model)
    );

    let updating: ImplItemFn = parse_quote! {
        async fn updating(
            &mut self,
            _changes: &::laravel::model::Changes<Self>,
        ) -> ::laravel::Result<()> {
            Err(::laravel::Error::msg(#message))
        }
    };

    item.items.push(syn::ImplItem::Fn(updating));

    quote! {
        #item
    }
    .into()
}
