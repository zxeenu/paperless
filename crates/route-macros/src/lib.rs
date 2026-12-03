use proc_macro::TokenStream;
use quote::{format_ident, quote};
use syn::{
    Expr, Ident, ItemFn, LitStr, Token, Type,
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
    options: Vec<RouteOption>,
}

impl Parse for RouteArgs {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let mut path = None;
        let mut group = None;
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
                        "Expected `path`, `group`, `middleware`, or `without_middleware`",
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
            options,
        })
    }
}

fn route(method: &str, args: TokenStream, input: TokenStream) -> TokenStream {
    let args = parse_macro_input!(args as RouteArgs);
    let handler = parse_macro_input!(input as ItemFn);

    let handler_name = &handler.sig.ident;
    let register_name = format_ident!("__paperless_register_{}", handler_name);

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

    let method = Ident::new(method, proc_macro2::Span::call_site());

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
            let route = router.#method(#path, #handler_name);

            #(#options)*
        }

        crate::inventory::submit! {
            crate::routes::RouteRegistration {
                group: #group,
                register: #register_name,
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
