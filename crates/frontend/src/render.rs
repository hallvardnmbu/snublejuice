use axum::{
    Json,
    extract::State,
    http::{HeaderMap, header::CACHE_CONTROL},
    response::{Html, IntoResponse, Redirect, Response},
};
use axum_extra::extract::cookie::{Cookie, CookieJar};
use minijinja::{Environment, Value, context};
use regex::Regex;
use rust_embed::RustEmbed;
use serde::Serialize;
use std::sync::OnceLock;
use time::Duration as TimeDuration;

use authentication::middle::MaybeAuthenticate;
use shared::{
    flash::{is_production, take_flash},
    models::{Product, User},
    query::Parameters,
    state::AppState,
    subdomain::{Subdomain, landing_url_from_host},
};

#[derive(RustEmbed)]
#[folder = "templates/"]
struct Templates;

static ENV: OnceLock<Environment<'static>> = OnceLock::new();

fn get_env() -> &'static Environment<'static> {
    ENV.get_or_init(|| {
        let mut env = Environment::new();
        for name in Templates::iter() {
            let content = Templates::get(&name).unwrap();
            let source = std::str::from_utf8(content.data.as_ref()).unwrap();
            env.add_template_owned(name.into_owned(), source.to_owned())
                .unwrap();
        }
        env.add_filter("storelike_filter", |stores: Value, pattern: &str| {
            let Ok(re) = Regex::new(&format!(
                r"(?i)(^|[^a-zæøåA-ZÆØÅ]){}([^a-zæøåA-ZÆØÅ]|$)",
                regex::escape(pattern)
            )) else {
                return Vec::new();
            };
            let Ok(iter) = stores.try_iter() else {
                return Vec::new();
            };
            iter.filter(|s| s.as_str().map(|s| re.is_match(s)).unwrap_or(false))
                .collect::<Vec<_>>()
        });
        env.add_filter("only_in", |stores: Vec<String>, selected: Value| {
            let selected: Vec<String> = selected
                .try_iter()
                .map(|iter| iter.filter_map(|s| s.as_str().map(String::from)).collect())
                .unwrap_or_default();
            let mut stores: Vec<String> = stores
                .into_iter()
                .filter(|s| selected.contains(s))
                .collect();
            stores.sort();
            stores
        });
        env.add_filter("truncate", |value: String, max: u32| -> String {
            let max = max as usize;
            let chars: Vec<char> = value.chars().collect();
            if chars.len() <= max {
                value
            } else {
                format!("{}…", chars[..max].iter().collect::<String>())
            }
        });
        env.add_filter("capitalize", |value: String| -> String {
            let mut chars = value.chars();
            match chars.next() {
                None => String::new(),
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
            }
        });
        env.add_filter("large_price_change", |item: Value| -> bool {
            let num = |k| item.get_attr(k).ok().and_then(|v| f64::try_from(v).ok());
            let Some(price) = num("price") else {
                return false;
            };
            let prices: Vec<f64> = item
                .get_attr("prices")
                .ok()
                .and_then(|v| v.try_iter().ok())
                .map(|it| it.filter_map(|p| f64::try_from(p).ok()).collect())
                .unwrap_or_default();
            is_large_price_change(price, num("oldprice"), &prices)
        });
        env
    })
}

/// Flag price changes > |4000| or extreme swings (low -> high -> low) as suspicious.
fn is_large_price_change(price: f64, oldprice: Option<f64>, prices: &[f64]) -> bool {
    let Some(old) = oldprice.filter(|&o| o > 0.0) else {
        return false;
    };
    if (price - old).abs() > 4000.0 {
        return true;
    }
    if price <= 0.0 {
        return false;
    }
    let history = match prices.last() {
        Some(&last) if (last - price).abs() < 1e-6 => &prices[..prices.len() - 1],
        _ => prices,
    };
    let extreme_swing = old > price * 2.0 || price > old * 2.0;
    extreme_swing && history.iter().any(|&p| (p - price).abs() <= price * 0.25)
}

#[derive(Serialize)]
pub struct ProductsResponse {
    pub html: String,
    pub page: i64,
    pub max_page: u64,
}

pub fn empty_parameters() -> Parameters {
    Parameters {
        page: None,
        sort: None,
        ascending: None,
        favourites: None,
        latitude: None,
        longitude: None,
        distance: None,
        category: None,
        country: None,
        pair: None,
        price: None,
        cprice: None,
        volume: None,
        cvolume: None,
        alcohol: None,
        calcohol: None,
        year: None,
        cyear: None,
        search: None,
        storelike: None,
        store_vinmonopolet: None,
        store_taxfree: None,
    }
}

pub fn render_landing(user: Option<User>, domain: &str, message: Option<String>) -> String {
    let tmpl = get_env().get_template("pages/landing.html").unwrap();
    tmpl.render(context! { user, domain, message }).unwrap()
}

pub fn render_account(
    action: &str,
    user: Option<User>,
    landing_url: &str,
    message: Option<String>,
) -> String {
    let tmpl = get_env().get_template("pages/account.html").unwrap();
    tmpl.render(context! { action, user, landing_url, message })
        .unwrap()
}

fn host_landing_url(headers: &HeaderMap) -> String {
    let host = headers
        .get("host")
        .and_then(|h| h.to_str().ok())
        .unwrap_or("snublejuice.no");
    landing_url_from_host(host)
}

pub struct ProductsPageData<'a> {
    pub data: &'a [Product],
    pub is_taxfree: bool,
    pub favourites: bool,
    pub user: Option<User>,
    pub landing_url: &'a str,
    pub message: Option<String>,
    pub page: i64,
    pub max_page: u64,
    pub parameters: &'a Parameters,
    pub prices_updated: bool,
    pub stores: &'a [String],
    pub countries: &'a [String],
    pub pairs: &'a [String],
}

pub fn render_products_page(ctx: ProductsPageData<'_>) -> String {
    let tmpl = get_env().get_template("pages/products.html").unwrap();
    tmpl.render(context! {
        data => ctx.data,
        is_taxfree => ctx.is_taxfree,
        favourites => ctx.favourites,
        user => ctx.user,
        landing_url => ctx.landing_url,
        message => ctx.message,
        page => ctx.page,
        max_page => ctx.max_page,
        parameters => ctx.parameters,
        prices_updated => ctx.prices_updated,
        nearby_stores => Option::<Vec<String>>::None,
        stores => ctx.stores,
        countries => ctx.countries,
        pairs => ctx.pairs,
    })
    .unwrap()
}

#[allow(clippy::too_many_arguments)]
pub fn render_product_results(
    data: &[Product],
    is_taxfree: bool,
    user: Option<User>,
    page: i64,
    max_page: u64,
    parameters: &Parameters,
    prices_updated: bool,
    nearby_stores: Option<Vec<String>>,
) -> String {
    let tmpl = get_env().get_template("components/results.html").unwrap();
    tmpl.render(context! {
        data,
        is_taxfree,
        user,
        page,
        max_page,
        parameters,
        prices_updated,
        nearby_stores,
    })
    .unwrap()
}

async fn render_site_page(
    state: AppState,
    subdomain: Subdomain,
    headers: HeaderMap,
    jar: CookieJar,
    user: Option<User>,
    favourites: bool,
) -> (CookieJar, Html<String>) {
    let landing_url = host_landing_url(&headers);

    let (mut jar, message) = take_flash(jar);

    // One "fresh" visit per visitor per month per subdomain; the cookie holds the month last counted.
    // No `Domain` attribute, so the cookie is host-only and each subdomain counts the visitor separately.
    let month = chrono::Local::now().format("%Y-%m").to_string();
    if is_production() && jar.get("visitor").is_none_or(|c| c.value() != month) {
        database::metadata::increment_visitor(&state.db, &month, subdomain.name(), true).await;
        jar = jar.add(
            Cookie::build(("visitor", month))
                .path("/")
                .secure(true)
                .max_age(TimeDuration::days(35)),
        );
    }

    let html = match subdomain {
        Subdomain::Landing => render_landing(user, landing_url.trim_start_matches("//"), message),
        Subdomain::Vinmonopolet | Subdomain::Taxfree => {
            let is_taxfree = subdomain.is_taxfree();
            let store_field = if is_taxfree {
                "taxfree.stores"
            } else {
                "stores"
            };
            let mut parameters = empty_parameters();
            if favourites {
                parameters.favourites = Some(true);
            }

            let (prices_updated, stores, countries, mut pairs) = tokio::join!(
                database::metadata::get_prices_updated(&state.db, subdomain.name()),
                database::metadata::get_distinct(&state.db, store_field, is_taxfree),
                database::metadata::get_distinct(&state.db, "country", is_taxfree),
                database::metadata::get_distinct(&state.db, "pair", is_taxfree),
            );
            pairs.sort();

            let pipeline = parameters.to_pipeline(&subdomain, &user, prices_updated, &None);
            let filter = parameters.to_filter(&subdomain, &user, prices_updated, &None);
            let (products, max_page) = tokio::join!(
                database::products::get_products(&state.db, pipeline),
                database::products::get_max_page(&state.db, filter),
            );

            render_products_page(ProductsPageData {
                data: &products,
                is_taxfree,
                favourites,
                user,
                landing_url: &landing_url,
                message,
                page: 1,
                max_page,
                parameters: &parameters,
                prices_updated,
                stores: &stores,
                countries: &countries,
                pairs: &pairs,
            })
        }
    };
    (jar, Html(html))
}

pub async fn site(
    State(state): State<AppState>,
    subdomain: Subdomain,
    headers: HeaderMap,
    jar: CookieJar,
    MaybeAuthenticate(user): MaybeAuthenticate,
) -> (CookieJar, Html<String>) {
    render_site_page(state, subdomain, headers, jar, user, false).await
}

pub async fn favourites_site(
    State(state): State<AppState>,
    subdomain: Subdomain,
    headers: HeaderMap,
    jar: CookieJar,
    MaybeAuthenticate(user): MaybeAuthenticate,
) -> Response {
    if matches!(subdomain, Subdomain::Landing) || user.is_none() {
        return Redirect::to("/").into_response();
    }
    render_site_page(state, subdomain, headers, jar, user, true)
        .await
        .into_response()
}

pub async fn change_password_well_known() -> impl IntoResponse {
    (
        [(CACHE_CONTROL, "no-store")],
        Redirect::temporary("/account/password"),
    )
}

async fn account_page(
    action: &str,
    headers: HeaderMap,
    jar: CookieJar,
    user: Option<User>,
) -> impl IntoResponse {
    let landing_url = host_landing_url(&headers);
    let (jar, message) = take_flash(jar);
    let html = render_account(action, user, &landing_url, message);
    (jar, [(CACHE_CONTROL, "no-store")], Html(html))
}

pub async fn change_password_page(
    headers: HeaderMap,
    jar: CookieJar,
    MaybeAuthenticate(user): MaybeAuthenticate,
) -> impl IntoResponse {
    account_page("password", headers, jar, user).await
}

pub async fn delete_account_page(
    headers: HeaderMap,
    jar: CookieJar,
    MaybeAuthenticate(user): MaybeAuthenticate,
) -> impl IntoResponse {
    account_page("delete", headers, jar, user).await
}

pub async fn reminder_page(
    headers: HeaderMap,
    jar: CookieJar,
    MaybeAuthenticate(user): MaybeAuthenticate,
) -> impl IntoResponse {
    account_page("reminder", headers, jar, user).await
}

pub async fn fetch_products(
    State(state): State<AppState>,
    subdomain: Subdomain,
    MaybeAuthenticate(user): MaybeAuthenticate,
    Json(parameters): Json<Parameters>,
) -> Json<ProductsResponse> {
    if is_production() {
        let month = chrono::Local::now().format("%Y-%m").to_string();
        database::metadata::increment_visitor(&state.db, &month, subdomain.name(), false).await;
    }

    let prices_updated = database::metadata::get_prices_updated(&state.db, subdomain.name()).await;
    let page = parameters.page();

    let nearby_stores: Option<Vec<String>> =
        database::stores::get_closest_stores(&state.db, &subdomain, &parameters)
            .await
            .map(|stores| {
                stores
                    .into_iter()
                    .map(|store| store.name)
                    .collect::<Vec<String>>()
            });

    let products = database::products::get_products(
        &state.db,
        parameters.to_pipeline(&subdomain, &user, prices_updated, &nearby_stores),
    )
    .await;
    let max_page = database::products::get_max_page(
        &state.db,
        parameters.to_filter(&subdomain, &user, prices_updated, &nearby_stores),
    )
    .await;
    let html = render_product_results(
        &products,
        subdomain.is_taxfree(),
        user,
        page,
        max_page,
        &parameters,
        prices_updated,
        nearby_stores,
    );

    Json(ProductsResponse {
        html,
        page,
        max_page,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use shared::models::{Product, Taxfree};

    fn sample_product() -> Product {
        Product {
            index: 0,
            name: "Testvin".to_string(),
            price: 150.0,
            prices: vec![],
            discount: 25.0,
            volume: 75.0,
            alcohol: 13.5,
            literprice: 200.0,
            url: "https://example.com/vin".to_string(),
            stores: Some(vec![]),
            category: "Rødvin".to_string(),
            subcategory: None,
            country: "Frankrike".to_string(),
            district: None,
            subdistrict: None,
            description: None,
            storage: None,
            smell: None,
            taste: None,
            pair: None,
            year: None,
            oldprice: Some(200.0),
            colour: None,
            sugar: None,
            acid: None,
            sukker: None,
            syre: None,
            cork: None,
            allergens: None,
            characteristics: vec![],
            ingredients: vec![],
            updated: Some(true),
            aperitif: None,
            taxfree: Some(Taxfree {
                url: "https://example.com/tax".to_string(),
                price: 120.0,
                discount: 20.0,
                stores: Some(vec![]),
            }),
        }
    }

    #[test]
    fn detailed_panel_renders_traits_and_history() {
        let mut product = sample_product();
        product.prices = vec![200.0, 180.0, 150.0];
        product.sukker = Some("Under 3 gram".to_string());
        product.cork = Some("Skrukork".to_string());
        let html = render_product_results(
            &[product],
            false,
            None,
            1,
            1,
            &empty_parameters(),
            true,
            None,
        );
        assert!(html.contains("Under 3 gram"));
        assert!(html.contains("Skrukork"));
        assert!(!html.contains("Allergener"));
        assert!(html.contains(r#"class="history""#));
        assert!(html.contains(r#"data-prices="200.0,180.0,150.0""#));

        let html = render_product_results(
            &[sample_product()],
            false,
            None,
            1,
            1,
            &empty_parameters(),
            true,
            None,
        );
        assert!(!html.contains(r#"class="history""#));
    }

    #[test]
    fn only_in_lists_just_selected_stores() {
        let mut product = sample_product();
        product.stores = Some(vec!["Oslo".into(), "Bergen".into(), "Voss".into()]);
        let mut parameters = empty_parameters();
        parameters.store_vinmonopolet = Some(vec!["Bergen".into()]);
        let html = render_product_results(&[product], false, None, 1, 1, &parameters, true, None);
        assert!(html.contains("Bergen"));
        assert!(!html.contains("Oslo"));
        assert!(!html.contains("Voss"));
    }

    #[test]
    fn templates_extend_base_and_render() {
        let landing = render_landing(
            None,
            "snublejuice.no",
            Some("Feil brukernavn eller passord.".to_string()),
        );
        assert!(landing.contains(r#"href="//vinmonopolet.snublejuice.no""#));
        assert!(landing.contains(r#"href="//taxfree.snublejuice.no""#));
        assert!(landing.contains("<!doctype html>"));
        assert!(landing.contains(r#"href="/public/stylesheet.css""#));
        assert!(landing.contains("application/ld+json"));
        assert!(landing.contains("landing"));
        assert!(landing.contains("hero"));
        assert!(landing.contains("https://schema.org"));
        assert!(landing.contains("Feil brukernavn eller passord."));

        let parameters = empty_parameters();
        let products_vec = vec![sample_product()];
        let stores = vec!["oslo".to_string()];
        let countries = vec!["frankrike".to_string()];
        let pairs = vec!["storfe".to_string()];
        let products = render_products_page(ProductsPageData {
            data: &products_vec,
            is_taxfree: false,
            favourites: false,
            user: None,
            landing_url: "https://snublejuice.no",
            message: None,
            page: 1,
            max_page: 1,
            parameters: &parameters,
            prices_updated: true,
            stores: &stores,
            countries: &countries,
            pairs: &pairs,
        });
        assert!(products.contains(r#"href="/public/stylesheet.css""#));
        assert!(!products.contains("/public/scripts/dropdowns.js"));
        assert!(products.contains("/public/scripts/products.js"));
        assert!(products.contains("/public/scripts/filters.js"));
        assert!(products.contains(r#"id="product-results""#));
        assert!(products.contains(r#"id="nsearch""#));
        assert!(products.contains(r#"id="category""#));
        assert!(products.contains(r#"id="applyFilters""#));
        assert!(products.contains("Testvin"));
        assert!(products.contains(">Oslo</label>"));
        assert!(products.contains(">Frankrike</label>"));
        assert!(products.contains(">Storfe</label>"));
        assert!(!products.contains("landing"));
        assert!(!products.contains(r#"id="passwordUserForm""#));

        let user = User {
            user_id: mongodb::bson::oid::ObjectId::new(),
            username: "alice".to_string(),
            password: "hash".to_string(),
            email: "alice@example.com".to_string(),
            favourites: vec![0],
            notify: true,
        };
        let fav_products = render_products_page(ProductsPageData {
            data: &products_vec,
            is_taxfree: false,
            favourites: true,
            user: Some(user),
            landing_url: "https://snublejuice.no",
            message: Some("Flash melding".to_string()),
            page: 1,
            max_page: 1,
            parameters: &parameters,
            prices_updated: true,
            stores: &stores,
            countries: &countries,
            pairs: &pairs,
        });
        assert!(fav_products.contains(r#"data-href="&#x2f;""#));
        assert!(fav_products.contains("Alle produkter"));
        assert!(fav_products.contains("Flash melding"));
        assert!(fav_products.contains(r#"action="/account/password""#));
        assert!(!fav_products.contains(r#"id="toggleNearby""#));
        assert!(!fav_products.contains("Butikk eller by"));
    }

    #[test]
    fn price_block_renders_vin_and_taxfree() {
        let parameters = empty_parameters();
        let vin = render_product_results(
            &[sample_product()],
            false,
            None,
            1,
            1,
            &parameters,
            true,
            None,
        );
        assert!(vin.contains("<span>KR</span>"));
        assert!(vin.contains("<span>%</span>"));
        assert!(vin.contains("strikethrough"));
        assert!(vin.contains(r#"class="prices""#));

        let tax = render_product_results(
            &[sample_product()],
            true,
            None,
            1,
            1,
            &parameters,
            true,
            None,
        );
        assert!(tax.contains("<span>KR</span>"));
        assert!(tax.contains("<span>%</span>"));
        assert!(tax.contains("strikethrough"));
        assert!(tax.contains("example.com"));
    }

    #[test]
    fn large_price_change_renders_disclaimer_and_note() {
        let parameters = empty_parameters();
        let cases = [
            (100.0, 6200.0, vec![], true),
            (6200.0, 100.0, vec![], true),
            (100.0, 6100.0, vec![], true),
            (200.0, 5000.0, vec![200.0, 5000.0, 200.0], true),
            (5000.0, 200.0, vec![5000.0, 200.0, 5000.0], true),
            (400.0, 1000.0, vec![1000.0, 1000.0, 400.0], false),
        ];
        for (price, old, prices, expected) in cases {
            let mut p = sample_product();
            p.price = price;
            p.oldprice = Some(old);
            p.prices = prices;
            let html = render_product_results(&[p], false, None, 1, 1, &parameters, true, None);
            assert_eq!(html.contains(r#"class="disclaimer""#), expected);
            assert_eq!(html.contains(r#"class="disclaimer-note""#), expected);
        }
    }

    #[test]
    fn account_popup_renders_only_available_actions() {
        let guest = render_landing(None, "snublejuice.no", None);
        assert!(guest.contains(r#"id="accountDialog""#));
        assert!(guest.contains(r#"data-account-open="loginPanel""#));
        assert!(guest.contains(r#"data-account-panel="registerPanel""#));
        assert!(guest.contains(r#"id="loginForm""#));
        assert!(guest.contains(r#"action="/account/signup""#));
        assert!(!guest.contains(r#"action="/account/delete""#));

        let user = User {
            user_id: mongodb::bson::oid::ObjectId::new(),
            username: "alice".to_string(),
            password: "hash".to_string(),
            email: "alice@example.com".to_string(),
            favourites: vec![],
            notify: true,
        };
        let signed_in = render_landing(Some(user.clone()), "snublejuice.no", None);
        assert!(signed_in.contains(r#"data-account-open="profile""#));
        assert!(signed_in.contains(r#"data-account-close="all""#));
        assert_eq!(signed_in.matches(r#"data-account-close="panel""#).count(), 3);
        for action in ["notification", "password", "delete", "logout"] {
            assert!(signed_in.contains(format!(r#"action="/account/{action}""#).as_str()));
        }
        assert!(!signed_in.contains(r#"id="loginForm""#));
        assert!(!signed_in.contains(r#"id="registerForm""#));

        let standalone = render_account("password", Some(user), "https://snublejuice.no", None);
        assert!(standalone.contains(r#"action="/account/password""#));
        assert!(!standalone.contains(r#"id="accountDialog""#));
        assert!(!standalone.contains("/public/scripts/account.js"));
    }

    #[tokio::test]
    async fn account_pages_and_well_known_redirect() {
        let user = User {
            user_id: mongodb::bson::oid::ObjectId::new(),
            username: "alice".to_string(),
            password: "hash".to_string(),
            email: "alice@example.com".to_string(),
            favourites: vec![],
            notify: true,
        };
        for (action, expected_form) in [
            ("password", r#"action="/account/password""#),
            ("delete", r#"action="/account/delete""#),
            ("reminder", r#"action="/account/notification""#),
        ] {
            let out = render_account(action, None, "https://snublejuice.no", None);
            assert!(out.contains(r#"action="/account/login""#));
            let signed_in =
                render_account(action, Some(user.clone()), "https://snublejuice.no", None);
            assert!(signed_in.contains(expected_form));
        }

        let res = change_password_well_known().await.into_response();
        assert_eq!(res.status(), axum::http::StatusCode::TEMPORARY_REDIRECT);
        assert_eq!(
            res.headers().get(axum::http::header::LOCATION).unwrap(),
            "/account/password"
        );
        assert_eq!(res.headers().get(CACHE_CONTROL).unwrap(), "no-store");

        let page_res = change_password_page(
            HeaderMap::new(),
            CookieJar::new(),
            MaybeAuthenticate(Some(user)),
        )
        .await
        .into_response();
        assert_eq!(page_res.status(), axum::http::StatusCode::OK);
        assert_eq!(page_res.headers().get(CACHE_CONTROL).unwrap(), "no-store");
    }
}
