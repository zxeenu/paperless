use proc_macro::TokenStream;
use quote::{format_ident, quote};
use syn::{
    Expr, Ident, ItemFn, LitInt, LitStr, Token, Type,
    parse::{Parse, ParseStream},
    parse_macro_input,
    punctuated::Punctuated,
};

enum RouteOption {
    Middleware(Expr),
    WithoutMiddleware(Type),
    Props(Type),
    Body(Type),
    Query(Type),
}

struct RouteArgs {
    path: LitStr,
    group: Ident,
    responses: Vec<u16>,
    options: Vec<RouteOption>,
}

impl Parse for RouteArgs {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let mut path = None;
        let mut group = None;
        let mut props = false;
        let mut body = false;
        let mut query = false;
        let mut responses = None;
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

                "props" => {
                    if props {
                        return Err(syn::Error::new(name.span(), "`props` can only be specified once"));
                    }

                    input.parse::<Token![=]>()?;
                    let ty: Type = input.parse()?;

                    options.push(RouteOption::Props(ty));
                    props = true;
                }

                "body" => {
                    if body {
                        return Err(syn::Error::new(name.span(), "`body` can only be specified once"));
                    }

                    input.parse::<Token![=]>()?;
                    let ty: Type = input.parse()?;

                    options.push(RouteOption::Body(ty));
                    body = true;
                }

                "query" => {
                    if query {
                        return Err(syn::Error::new(name.span(), "`query` can only be specified once"));
                    }

                    input.parse::<Token![=]>()?;
                    let ty: Type = input.parse()?;

                    options.push(RouteOption::Query(ty));
                    query = true;
                }

                "responses" => {
                    if responses.is_some() {
                        return Err(syn::Error::new(name.span(), "`responses` can only be specified once"));
                    }

                    let content;
                    syn::parenthesized!(content in input);

                    let statuses = Punctuated::<LitInt, Token![,]>::parse_terminated(&content)?;

                    let mut parsed = Vec::new();

                    for status in statuses {
                        let code = status.base10_parse::<u16>()?;

                        if !(100..=599).contains(&code) {
                            return Err(syn::Error::new(
                                status.span(),
                                "HTTP status codes must be between 100 and 599",
                            ));
                        }

                        if parsed.contains(&code) {
                            return Err(syn::Error::new(status.span(), "Duplicate HTTP status code"));
                        }

                        parsed.push(code);
                    }

                    if parsed.is_empty() {
                        return Err(syn::Error::new(
                            name.span(),
                            "`responses` must contain at least one status code",
                        ));
                    }

                    responses = Some(parsed);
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
                        "Expected `path`, `group`, `body`, `query`, `props`, `responses`, `middleware`, or `without_middleware`",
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
            responses: responses.unwrap_or_else(|| vec![200]),
            options,
        })
    }
}

fn json_response_type(output: &syn::ReturnType) -> Option<&Type> {
    let syn::ReturnType::Type(_, ty) = output else {
        return None;
    };

    let Type::Path(ty) = ty.as_ref() else {
        return None;
    };

    let segment = ty.path.segments.last()?;

    if segment.ident != "Result" {
        return None;
    }

    let syn::PathArguments::AngleBracketed(arguments) = &segment.arguments else {
        return None;
    };

    let result_type = arguments.args.iter().find_map(|argument| {
        if let syn::GenericArgument::Type(ty) = argument {
            Some(ty)
        } else {
            None
        }
    })?;

    // `(StatusCode, Json<T>)` answers with a status of its own, such as `201 Created`.
    let response_type = match result_type {
        Type::Tuple(tuple) if tuple.elems.len() == 2 => tuple.elems.last()?,
        other => other,
    };

    let Type::Path(response) = response_type else {
        return None;
    };

    let segment = response.path.segments.last()?;

    if segment.ident != "Json" {
        return None;
    }

    let syn::PathArguments::AngleBracketed(arguments) = &segment.arguments else {
        return None;
    };

    arguments.args.iter().find_map(|argument| {
        if let syn::GenericArgument::Type(ty) = argument {
            Some(ty)
        } else {
            None
        }
    })
}

fn route(method: &str, args: TokenStream, input: TokenStream) -> TokenStream {
    let args = parse_macro_input!(args as RouteArgs);
    let handler = parse_macro_input!(input as ItemFn);

    let handler_name = &handler.sig.ident;

    let register_name = format_ident!("__paperless_register_{}", handler_name);
    let openapi_register_name = format_ident!("__paperless_openapi_{}", handler_name);

    let path = args.path;

    let group = match args.group.to_string().as_str() {
        "Web" => quote!(crate::routes::RouteGroup::Web),
        "Platform" => quote!(crate::routes::RouteGroup::Platform),
        "Api" => quote!(crate::routes::RouteGroup::Api),
        _ => {
            return syn::Error::new(args.group.span(), "Route group must be `Web`, `Platform`, or `Api`")
                .to_compile_error()
                .into();
        }
    };

    let method = Ident::new(method, proc_macro2::Span::call_site());

    let options = args.options.iter().filter_map(|option| match option {
        RouteOption::Middleware(middleware) => Some(quote! {
            route.middleware(#middleware);
        }),

        RouteOption::WithoutMiddleware(middleware) => Some(quote! {
            route.without_middleware::<#middleware>();
        }),

        RouteOption::Props(_) | RouteOption::Body(_) | RouteOption::Query(_) => None,
    });

    // Register the explicitly declared request body schema.
    let body_registration = args.options.iter().find_map(|option| match option {
        RouteOption::Body(body) => Some(quote! {
            let operation = operation.body::<#body>();
        }),

        _ => None,
    });

    // Register the explicitly declared query parameter schema.
    let query_registration = args.options.iter().find_map(|option| match option {
        RouteOption::Query(query) => Some(quote! {
            let operation = operation.query::<#query>();
        }),

        _ => None,
    });

    // Register typed JSON response schemas, for the success statuses only: errors have their own.
    let response_registration = match json_response_type(&handler.sig.output) {
        Some(response_type) => {
            let registrations = args
                .responses
                .iter()
                .filter(|status| (200..300).contains(*status))
                .map(|status| {
                    quote! {
                        let operation = operation.response::<#response_type>(#status);
                    }
                });

            quote! {
                #(#registrations)*
            }
        }

        None => quote! {},
    };

    // Register explicitly declared page props response schemas.
    let props_registration = args.options.iter().filter_map(|option| match option {
        RouteOption::Props(props) => {
            let registrations = args.responses.iter().map(|status| {
                quote! {
                    let operation = operation.response::<#props>(#status);
                }
            });

            Some(quote! {
                #(#registrations)*
            })
        }

        _ => None,
    });

    quote! {
        #handler

        fn #register_name(
            router: &mut ::laravel::routing::Router,
        ) {
            let route = router.#method(#path, #handler_name);

            #(#options)*
        }

        fn #openapi_register_name(
            mut provider: ::laravel_openapi::OpenApiServiceProvider,
        ) -> ::laravel_openapi::OpenApiServiceProvider {
            provider = provider.operation(#handler_name, |operation| {
                let operation = operation;

                #body_registration

                #query_registration

                #response_registration

                #(#props_registration)*

                operation
            });

            provider
        }

        crate::inventory::submit! {
            crate::routes::RouteRegistration {
                group: #group,
                path: #path,
                register: #register_name,
                openapi: #openapi_register_name,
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
