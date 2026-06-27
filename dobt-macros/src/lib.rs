use proc_macro::TokenStream;
use proc_macro2::TokenStream as TokenStream2;
use quote::{format_ident, quote};
use syn::{
    FnArg, Ident, ItemTrait, Pat, Path, PathArguments, Result, Token, TraitItem, TraitItemFn,
    parse::Parse, parse::ParseStream, parse_macro_input, spanned::Spanned,
};

struct AdapterArgs {
    macro_name: Ident,
}

impl Parse for AdapterArgs {
    fn parse(input: ParseStream<'_>) -> Result<Self> {
        let key: Ident = input.parse()?;
        if key.to_string() != "adapter_macro" {
            return Err(syn::Error::new(
                key.span(),
                "expected `adapter_macro = some_macro_name`",
            ));
        }

        input.parse::<Token![=]>()?;
        let macro_name = input.parse()?;

        if !input.is_empty() {
            return Err(syn::Error::new(
                input.span(),
                "unexpected tokens after adapter macro name",
            ));
        }

        Ok(Self { macro_name })
    }
}

#[proc_macro_attribute]
pub fn db_tx_adapter(attr: TokenStream, item: TokenStream) -> TokenStream {
    let trait_item = parse_macro_input!(item as ItemTrait);
    let explicit_macro_name = match parse_adapter_macro_name(attr) {
        Ok(macro_name) => macro_name,
        Err(error) => {
            let compile_error = error.to_compile_error();
            return quote! {
                #trait_item
                #compile_error
            }
            .into();
        }
    };

    match expand_db_tx_adapter(explicit_macro_name, trait_item) {
        Ok(tokens) => tokens.into(),
        Err(error) => error.to_compile_error().into(),
    }
}

#[proc_macro]
pub fn runtime_adapter_for(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as RuntimeAdapterInput);
    expand_runtime_adapter_for(input).into()
}

fn parse_adapter_macro_name(attr: TokenStream) -> Result<Option<Ident>> {
    if attr.is_empty() {
        return Ok(None);
    }

    syn::parse::<AdapterArgs>(attr).map(|args| Some(args.macro_name))
}

fn expand_db_tx_adapter(
    explicit_macro_name: Option<Ident>,
    trait_item: ItemTrait,
) -> Result<TokenStream2> {
    let trait_vis = &trait_item.vis;
    let helper_macro = helper_macro_for_trait(&trait_item.ident);
    let explicit_macro_export = explicit_macro_name.and_then(|explicit_macro_name| {
        if explicit_macro_name.to_string() == helper_macro.to_string() {
            None
        } else {
            Some(quote! {
                #trait_vis use #helper_macro as #explicit_macro_name;
            })
        }
    });
    let trait_methods = trait_item
        .items
        .iter()
        .filter_map(|item| match item {
            TraitItem::Fn(method) => Some(adapter_method(method)),
            _ => None,
        })
        .collect::<Result<Vec<_>>>()?;

    Ok(quote! {
        #trait_item

        macro_rules! #helper_macro {
            (
                $(#[$db_meta:meta])*
                $db_vis:vis enum $db_enum:ident;

                $(#[$tx_meta:meta])*
                $tx_vis:vis enum $tx_enum:ident < $lifetime:lifetime >;

                impl $db_trait:ident for $db_impl_target:ty;
                impl $tx_trait:ident for $tx_impl_target:ty;
                error $error:ty;

                variants {
                    $(
                        $variant:ident($db_ty:ty, $tx_ty:ty)
                    ),+ $(,)?
                }
            ) => {
                $(#[$db_meta])*
                $db_vis enum $db_enum {
                    $(
                        $variant($db_ty),
                    )+
                }

                impl $db_trait for $db_impl_target {
                    type Tx<$lifetime> = $tx_enum<$lifetime>;

                    async fn begin(&self) -> Result<Self::Tx<'_>, $error> {
                        match self {
                            $(
                                Self::$variant(db) => Ok($tx_enum::$variant(db.begin().await?)),
                            )+
                        }
                    }
                }

                $(#[$tx_meta])*
                $tx_vis enum $tx_enum<$lifetime> {
                    $(
                        $variant($tx_ty),
                    )+
                }

                impl $tx_trait for $tx_impl_target {
                    #(#trait_methods)*
                }
            };
        }

        #[doc(hidden)]
        #trait_vis use #helper_macro;

        #explicit_macro_export
    })
}

struct RuntimeAdapterInput {
    trait_path: Path,
    adapter_body: TokenStream2,
}

impl Parse for RuntimeAdapterInput {
    fn parse(input: ParseStream<'_>) -> Result<Self> {
        input.parse::<Token![trait]>()?;
        let trait_path = input.parse()?;
        input.parse::<Token![;]>()?;
        let adapter_body = input.parse()?;

        Ok(Self {
            trait_path,
            adapter_body,
        })
    }
}

fn expand_runtime_adapter_for(input: RuntimeAdapterInput) -> TokenStream2 {
    let RuntimeAdapterInput {
        trait_path,
        adapter_body,
    } = input;
    let helper_macro = match helper_macro_path_for_trait(&trait_path) {
        Ok(helper_macro) => helper_macro,
        Err(error) => return error.to_compile_error(),
    };

    quote! {
        #helper_macro! {
            #adapter_body
        }
    }
}

fn helper_macro_path_for_trait(trait_path: &Path) -> Result<TokenStream2> {
    let trait_segment = trait_path.segments.last().ok_or_else(|| {
        syn::Error::new(trait_path.span(), "expected a trait path such as `DemoTx`")
    })?;

    if !matches!(trait_segment.arguments, PathArguments::None) {
        return Err(syn::Error::new(
            trait_segment.arguments.span(),
            "runtime_adapter_for trait path must not have generic arguments",
        ));
    }

    let helper_macro = helper_macro_for_trait(&trait_segment.ident);
    let module_segments = trait_path
        .segments
        .iter()
        .take(trait_path.segments.len().saturating_sub(1))
        .map(|segment| {
            if !matches!(segment.arguments, PathArguments::None) {
                Err(syn::Error::new(
                    segment.arguments.span(),
                    "runtime_adapter_for module path must not have generic arguments",
                ))
            } else {
                Ok(&segment.ident)
            }
        })
        .collect::<Result<Vec<_>>>()?;

    if module_segments.is_empty() {
        Ok(quote! { #helper_macro })
    } else if trait_path.leading_colon.is_some() {
        Ok(quote! { ::#(#module_segments)::*::#helper_macro })
    } else {
        Ok(quote! { #(#module_segments)::*::#helper_macro })
    }
}

fn helper_macro_for_trait(trait_name: &Ident) -> Ident {
    format_ident!("__dobt_adapter_for_{}", trait_name)
}

fn adapter_method(method: &TraitItemFn) -> Result<TokenStream2> {
    if method.default.is_some() {
        return Err(syn::Error::new(
            method.sig.ident.span(),
            "db_tx_adapter only supports required trait methods",
        ));
    }

    if !method.sig.generics.params.is_empty() {
        return Err(syn::Error::new(
            method.sig.generics.span(),
            "db_tx_adapter does not support generic trait methods",
        ));
    }

    let method_name = &method.sig.ident;
    let mut inputs = method.sig.inputs.iter();
    let receiver = inputs.next().ok_or_else(|| {
        syn::Error::new(
            method.sig.ident.span(),
            "db_tx_adapter methods must take a self receiver",
        )
    })?;

    if !matches!(receiver, FnArg::Receiver(_)) {
        return Err(syn::Error::new(
            receiver.span(),
            "first db_tx_adapter method argument must be self, &self, or &mut self",
        ));
    }

    let call_args = inputs
        .map(|input| match input {
            FnArg::Typed(arg) => pat_to_call_arg(&arg.pat),
            FnArg::Receiver(receiver) => Err(syn::Error::new(
                receiver.span(),
                "self receiver must be the first method argument",
            )),
        })
        .collect::<Result<Vec<_>>>()?;

    if method_name != "commit" && call_args.len() != 1 {
        return Err(syn::Error::new(
            method.sig.inputs.span(),
            "db_tx_adapter methods other than commit must take exactly one params struct",
        ));
    }

    if method_name == "commit" && !call_args.is_empty() {
        return Err(syn::Error::new(
            method.sig.inputs.span(),
            "commit must not take params",
        ));
    }

    let sig = &method.sig;
    let backend_call = if method.sig.asyncness.is_some() {
        quote! {
            tx.#method_name(#(#call_args),*).await
        }
    } else {
        quote! {
            tx.#method_name(#(#call_args),*)
        }
    };

    Ok(quote! {
        #sig {
            match self {
                $(
                    Self::$variant(tx) => #backend_call,
                )+
            }
        }
    })
}

fn pat_to_call_arg(pat: &Pat) -> Result<TokenStream2> {
    match pat {
        Pat::Ident(ident) if ident.by_ref.is_none() && ident.subpat.is_none() => {
            let ident = &ident.ident;
            Ok(quote! { #ident })
        }
        _ => Err(syn::Error::new(
            pat.span(),
            "db_tx_adapter method params must use a simple identifier pattern",
        )),
    }
}
