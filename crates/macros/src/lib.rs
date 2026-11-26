use proc_macro::TokenStream;
use quote::{format_ident, quote};
use syn::{Attribute, Data, DeriveInput, Fields, LitStr, parse_macro_input};

#[derive(Clone, Copy)]
enum Dir {
    Asc,
    Desc,
}

#[proc_macro_attribute]
pub fn pagination(attr: TokenStream, item: TokenStream) -> TokenStream {
    let mut input = parse_macro_input!(item as DeriveInput);

    let mut table: Option<LitStr> = None;
    let mut key = LitStr::new("id", proc_macro2::Span::call_site());
    let mut context: Option<syn::Path> = None;
    let parser = syn::meta::parser(|meta| {
        if meta.path.is_ident("table") {
            table = Some(meta.value()?.parse()?);
            Ok(())
        } else if meta.path.is_ident("key") {
            key = meta.value()?.parse()?;
            Ok(())
        } else if meta.path.is_ident("context") {
            context = Some(meta.value()?.parse()?);
            Ok(())
        } else {
            Err(meta.error("se esperaba `table = \"...\"` o  `key = \"...\"`"))
        }
    });

    parse_macro_input!(attr with parser);

    match expand(&mut input, table, key, context) {
        Ok(generated) => quote!( #input #generated ).into(),
        Err(err) => {
            let err = err.to_compile_error();
            quote!( #input #err).into()
        }
    }
}

fn order_attr(attr: &Attribute) -> syn::Result<Option<Dir>> {
    let segs: Vec<String> = attr
        .path()
        .segments
        .iter()
        .map(|s| s.ident.to_string())
        .collect();
    match segs
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["pagination", "asc"] => Ok(Some(Dir::Asc)),
        ["pagination", "desc"] => Ok(Some(Dir::Desc)),
        ["pagination"] => {
            let mut dir = None;
            attr.parse_nested_meta(|meta| {
                dir = Some(if meta.path.is_ident("asc") {
                    Dir::Asc
                } else if meta.path.is_ident("desc") {
                    Dir::Desc
                } else {
                    return Err(meta.error("se esperaba `asc` o `desc`"));
                });
                Ok(())
            })?;
            Ok(dir)
        }
        _ => Ok(None),
    }
}

fn expand(
    input: &mut DeriveInput,
    table: Option<LitStr>,
    key: LitStr,
    context: Option<syn::Path>,
) -> syn::Result<proc_macro2::TokenStream> {
    let ident = input.ident.clone();
    let Some(table) = table else {
        return Err(syn::Error::new_spanned(
            &ident,
            "falta `#[pagination(table = \"...\")]`",
        ));
    };
    let Data::Struct(data) = &mut input.data else {
        return Err(syn::Error::new_spanned(
            &ident,
            "`#[pagination]` solo funciona en structs",
        ));
    };
    let Fields::Named(fields) = &mut data.fields else {
        return Err(syn::Error::new_spanned(
            &ident,
            "`#[pagination]` necesita campos con nombre",
        ));
    };
    let ctx_attr = context.map(|c| quote!(, context = #c));

    let mut order = Vec::new();
    for field in fields.named.iter_mut() {
        let mut dir = None;
        let mut err = None;

        field.attrs.retain(|a| match order_attr(a) {
            Ok(Some(d)) => {
                dir = Some(d);
                false
            }
            Ok(None) => true,
            Err(e) => {
                err = Some(e);
                false
            }
        });

        if let Some(e) = err {
            return Err(e);
        }
        if let Some(d) = dir {
            order.push((field.ident.clone().unwrap(), field.ty.clone(), d));
        }
    }

    let key_ident = format_ident!("{}", key.value());
    if !order.iter().any(|(f, _, _)| *f == key_ident) {
        let Some(key_field) = fields
            .named
            .iter()
            .find(|f| f.ident.as_ref() == Some(&key_ident))
        else {
            return Err(syn::Error::new_spanned(
                &ident,
                format!(
                    "#[pagination] requiere el campo `{}` como desempate",
                    key.value()
                ),
            ));
        };
        order.push((key_ident, key_field.ty.clone(), Dir::Asc));
    }

    let t = table.value();
    let n = order.len();
    let order_by = order
        .iter()
        .map(|(f, _, d)| {
            format!(
                "{f} {}",
                match d {
                    Dir::Asc => "ASC",
                    Dir::Desc => "DESC",
                }
            )
        })
        .collect::<Vec<_>>()
        .join(", ");

    let where_ = (0..n)
        .map(|i| {
            let mut parts: Vec<String> = (0..i)
                .map(|j| format!("{} = ?{}", order[j].0, j + 1))
                .collect();
            let op = match order[i].2 {
                Dir::Asc => ">",
                Dir::Desc => "<",
            };
            parts.push(format!("{} {op} ?{}", order[i].0, i + 1));
            format!("({})", parts.join(" AND "))
        })
        .collect::<Vec<_>>()
        .join(" OR ");

    let first_page = LitStr::new(
        &format!(
            r#"
        SELECT * FROM {t} ORDER BY {order_by} LIMIT ?1
        "#
        ),
        table.span(),
    );

    let next_page = LitStr::new(
        &format!(
            r#"
        SELECT * FROM {t} WHERE {where_} ORDER BY {order_by} LIMIT ?{}
        "#,
            n + 1
        ),
        table.span(),
    );
    let count = LitStr::new(
        &format!(
            r#"
    SELECT COUNT(*) FROM {t}
    "#
        ),
        table.span(),
    );

    let names: Vec<_> = order.iter().map(|(f, _, _)| f).collect();
    let types: Vec<_> = order.iter().map(|(_, t, _)| t).collect();
    let idx: Vec<_> = (0..n).map(syn::Index::from).collect();

    let edge_name = LitStr::new(&format!("{ident}Edge"), ident.span());
    let conn_name = LitStr::new(&format!("{ident}Connection"), ident.span());

    Ok(quote! {
        #[::juniper::graphql_object]
        #[graphql(name = #edge_name #ctx_attr)]
        impl crate::pagination::Edge<#ident> {
            fn cursor(&self) -> &str { &self.cursor }
            fn node(&self) -> &#ident { &self.node }
        }

        #[::juniper::graphql_object]
        #[graphql(name = #conn_name #ctx_attr)]
        impl crate::pagination::Connection<#ident> {
            fn total_count(&self) -> i32 { self.total_count }
            fn edges(&self) -> &[crate::pagination::Edge<#ident>] { &self.edges }
            fn page_info(&self) -> &crate::pagination::PageInfo { &self.page_info }
        }

        impl #ident {
            pub async fn paginate(
                db: &::sqlx::SqlitePool,
                first: ::std::option::Option<i32>,
                after: ::std::option::Option<::std::string::String>,
            ) -> ::std::result::Result<crate::pagination::Connection<Self>, ::sqlx::Error> {
                let args = crate::pagination::PageArgs::<( #(#types,)* )>::new(first, after)?;
                let rows = match &args.after {
                    ::std::option::Option::Some(c) => {
                        ::sqlx::query_as!(#ident, #next_page, #(c.#idx,)* args.limit)
                            .fetch_all(db).await?
                    }
                    ::std::option::Option::None => {
                        ::sqlx::query_as!(#ident, #first_page, args.limit)
                            .fetch_all(db).await?
                    }
                };
                let total_count = ::sqlx::query_scalar!(#count).fetch_one(db).await? as i32;
                ::std::result::Result::Ok(crate::pagination::Connection::from_rows(
                    rows, &args, total_count,
                    |n| crate::pagination::encode_cursor(&( #(n.#names.clone(),)* )),
                ))
            }
        }
    })
}
