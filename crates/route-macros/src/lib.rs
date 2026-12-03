use proc_macro::TokenStream;
use quote::{format_ident, quote};
use syn::{
    Expr, GenericArgument, Ident, ItemFn, LitStr, PathArguments, ReturnType, Token, Type,
    parse::{Parse, ParseStream},
    parse_macro_input,
    punctuated::Punctuated,
};

enum RouteOption {
    Middleware(Expr),
    WithoutMiddleware(Type),
}

struct RouteArgs {
    path: LitStr,
    group: Ident,
    response: Option<Type>,
    options: Vec<RouteOption>,
}

impl Parse for RouteArgs {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let mut path = None;
        let mut group = None;
        let mut response = None;
        let mut options = Vec::new();

        while !input.is_empty() {
            let name: Ident = input.parse()?;

            match name.to_string().as_str() {
                "path" => {
                    if path.is_some() {
                        return Err(syn::Error::new(name.span(), "`path` can only be specified once"));
                    }

                    input.parse::<Token![=]>()?;
                    path = Some(input.parse()?);
                }

                "group" => {
                    if group.is_some() {
                        return Err(syn::Error::new(name.span(), "`group` can only be specified once"));
                    }

                    input.parse::<Token![=]>()?;
                    group = Some(input.parse()?);
                }

                "response" => {
                    if response.is_some() {
                        return Err(syn::Error::new(name.span(), "`response` can only be specified once"));
                    }

                    input.parse::<Token![=]>()?;
                    response = Some(input.parse()?);
                }

                "middleware" => {
                    let content;
                    syn::parenthesized!(content in input);

                    let middleware = Punctuated::<Expr, Token![,]>::parse_terminated(&content)?;

                    options.extend(middleware.into_iter().map(RouteOption::Middleware));
                }

                "without_middleware" => {
                    let content;
                    syn::parenthesized!(content in input);

                    let middleware = Punctuated::<Type, Token![,]>::parse_terminated(&content)?;

                    options.extend(middleware.into_iter().map(RouteOption::WithoutMiddleware));
                }

                _ => {
                    return Err(syn::Error::new(
                        name.span(),
                        "Expected `path`, `group`, `response`, `middleware`, or `without_middleware`",
                    ));
                }
            }

            if !input.is_empty() {
                input.parse::<Token![,]>()?;
            }
        }

        Ok(Self {
            path: path.ok_or_else(|| input.error("Missing required argument `path`"))?,
            group: group.ok_or_else(|| input.error("Missing required argument `group`"))?,
            response,
            options,
        })
    }
}

/// Extracts the successful JSON response type from a handler's return type.
///
/// Supports:
/// - `laravel::Result<Json<T>>`
/// - `Result<Json<T>, E>`
/// - `Json<T>`
fn response_type(output: &ReturnType) -> syn::Result<Type> {
    let ReturnType::Type(_, output) = output else {
        return Err(syn::Error::new_spanned(output, "Route handlers must return a value"));
    };

    let mut ty = output.as_ref();

    // Unwrap Result<T, E>, if present.
    if let Type::Path(path) = ty {
        if let Some(segment) = path.path.segments.last() {
            if segment.ident == "Result" {
                let PathArguments::AngleBracketed(args) = &segment.arguments else {
                    return Err(syn::Error::new_spanned(ty, "Expected Result<T, E>"));
                };

                let Some(GenericArgument::Type(success)) = args.args.first() else {
                    return Err(syn::Error::new_spanned(ty, "Expected Result<T, E>"));
                };

                ty = success;
            }
        }
    }

    // Unwrap Json<T>.
    let Type::Path(path) = ty else {
        return Err(syn::Error::new_spanned(ty, "Expected Json<T> response"));
    };

    let Some(segment) = path.path.segments.last() else {
        return Err(syn::Error::new_spanned(ty, "Expected Json<T> response"));
    };

    if segment.ident != "Json" {
        return Err(syn::Error::new_spanned(
            ty,
            "Route handlers must return Json<T> responses",
        ));
    }

    let PathArguments::AngleBracketed(args) = &segment.arguments else {
        return Err(syn::Error::new_spanned(ty, "Expected Json<T>"));
    };

    let Some(GenericArgument::Type(response)) = args.args.first() else {
        return Err(syn::Error::new_spanned(ty, "Expected Json<T>"));
    };

    Ok(response.clone())
}

fn route(method: &str, args: TokenStream, input: TokenStream) -> TokenStream {
    let args = parse_macro_input!(args as RouteArgs);
    let handler = parse_macro_input!(input as ItemFn);

    let handler_name = &handler.sig.ident;
    let register_name = format_ident!("__paperless_register_{}", handler_name);
    let contract_response_name = format_ident!("__paperless_response_{}", handler_name);

    let path = args.path;

    let group = match args.group.to_string().as_str() {
        "Web" => quote!(crate::routes::RouteGroup::Web),
        "Api" => quote!(crate::routes::RouteGroup::Api),
        _ => {
            return syn::Error::new(args.group.span(), "Route group must be `Web` or `Api`")
                .to_compile_error()
                .into();
        }
    };

    // Use an explicitly declared response type when provided.
    // Otherwise, infer it from the handler's Json<T> return type.
    let response = match args.response {
        Some(response) => response,
        None => match response_type(&handler.sig.output) {
            Ok(response) => response,
            Err(error) => return error.to_compile_error().into(),
        },
    };

    // Unit responses represent endpoints without a response body.
    // ts-rs cannot declare `()` because it maps to TypeScript `null`.
    let response_declaration = if matches!(
        &response,
        Type::Tuple(tuple) if tuple.elems.is_empty()
    ) {
        quote! {
            String::from("void")
        }
    } else {
        quote! {
            <#response as ::ts_rs::TS>::decl(&Default::default())
        }
    };

    let method_ident = Ident::new(method, proc_macro2::Span::call_site());
    let method_name = method.to_uppercase();

    let options = args.options.iter().map(|option| match option {
        RouteOption::Middleware(middleware) => {
            quote! {
                route.middleware(#middleware);
            }
        }

        RouteOption::WithoutMiddleware(middleware) => {
            quote! {
                route.without_middleware::<#middleware>();
            }
        }
    });

    quote! {
        #handler

        fn #register_name(
            router: &mut ::laravel::routing::Router,
        ) {
            let route = router.#method_ident(#path, #handler_name);

            #(#options)*
        }

        fn #contract_response_name() -> String {
            #response_declaration
        }

        crate::inventory::submit! {
            crate::routes::RouteRegistration {
                group: #group,
                register: #register_name,
            }
        }

        crate::inventory::submit! {
            crate::routes::RouteContract {
                method: #method_name,
                url: #path,
                validation: "ValidationErrors",
                response: #contract_response_name,
            }
        }
    }
    .into()
}

/// Registers a route that responds to HTTP GET requests.
#[proc_macro_attribute]
pub fn get(args: TokenStream, input: TokenStream) -> TokenStream {
    route("get", args, input)
}

/// Registers a route that responds to HTTP POST requests.
#[proc_macro_attribute]
pub fn post(args: TokenStream, input: TokenStream) -> TokenStream {
    route("post", args, input)
}

/// Registers a route that responds to HTTP PUT requests.
#[proc_macro_attribute]
pub fn put(args: TokenStream, input: TokenStream) -> TokenStream {
    route("put", args, input)
}

/// Registers a route that responds to HTTP PATCH requests.
#[proc_macro_attribute]
pub fn patch(args: TokenStream, input: TokenStream) -> TokenStream {
    route("patch", args, input)
}

/// Registers a route that responds to HTTP DELETE requests.
#[proc_macro_attribute]
pub fn delete(args: TokenStream, input: TokenStream) -> TokenStream {
    route("delete", args, input)
}

/// Registers a route that responds to HTTP HEAD requests.
#[proc_macro_attribute]
pub fn head(args: TokenStream, input: TokenStream) -> TokenStream {
    route("head", args, input)
}

/// Registers a route that responds to HTTP OPTIONS requests.
#[proc_macro_attribute]
pub fn options(args: TokenStream, input: TokenStream) -> TokenStream {
    route("options", args, input)
}
