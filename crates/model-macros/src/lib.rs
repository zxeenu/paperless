use proc_macro::TokenStream;
use quote::quote;
use syn::{Fields, ImplItemFn, ItemImpl, ItemStruct, Type, parse_quote};

/// Adds optimistic concurrency support to a model.
///
/// Applied to a struct, this:
/// - Validates that the struct has a `version: i64` field.
/// - Generates its `Versioned` implementation.
///
/// Applied to a `Hooks` implementation, this:
/// - Injects an `updating()` hook that increments the version.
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

    let (impl_generics, ty_generics, where_clause) = item.generics.split_for_impl();

    quote! {
        #item

        impl #impl_generics crate::models::Versioned
            for #name #ty_generics #where_clause
        {
            fn version(&self) -> i64 {
                self.version
            }

            fn set_version(&mut self, version: i64) {
                self.version = version;
            }
        }
    }
    .into()
}

fn tenant_owned_struct(item: ItemStruct) -> TokenStream {
    let name = &item.ident;

    if let Err(error) = validate_tenant_id_field(&item) {
        return error.to_compile_error().into();
    }

    let (impl_generics, ty_generics, where_clause) = item.generics.split_for_impl();

    quote! {
        #item

        impl #impl_generics crate::models::TenantOwned
            for #name #ty_generics #where_clause
        {
            fn tenant_id(&self) -> ::laravel::db::sqlx::types::uuid::Uuid {
                self.tenant_id
            }
        }
    }
    .into()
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

    let updating: ImplItemFn = parse_quote! {
        async fn updating(
            &mut self,
            _changes: &::laravel::model::Changes<Self>,
        ) -> ::laravel::Result<()> {
            self.version += 1;

            Ok(())
        }
    };

    item.items.push(syn::ImplItem::Fn(updating));

    quote! {
        #item
    }
    .into()
}
