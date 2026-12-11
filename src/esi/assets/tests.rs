use super::*;
use crate::esi::cache::scratch_dir;
use crate::esi::test_server::{self, Reply, Server, asset_json};
use crate::esi::{EsiConfig, MOST_PAGES};
use std::sync::Arc;

fn client(base: &str, dir: Option<&std::path::Path>, retries: u32) -> Arc<EsiClient> {
    Arc::new(EsiClient::new(EsiConfig {
        base_url: base.to_string(),
        cache_dir: dir.map(std::path::Path::to_path_buf),
        bearer_https_only: false,
        retries,
        ..EsiConfig::default()
    }))
}

const STATION: i64 = 60_003_760;

/// Three pages of character 7's assets, a record each.
fn three_pages() -> test_server::Assets {
    let record = |item: i64| {
        vec![asset_json(
            item,
            34,
            10,
            (STATION, "station"),
            "Hangar",
            false,
        )]
    };
    test_server::Assets::new(7, "the-token", vec![record(1), record(2), record(3)])
}

async fn serve(stand_in: test_server::Assets) -> Server {
    Server::start(move |request| {
        stand_in
            .answer(request)
            .unwrap_or_else(|| Reply::new(404, ""))
    })
    .await
}

#[test]
fn a_record_is_read_from_the_recalled_shape_and_unknown_values_do_not_fail_it() {
    let read: Asset = serde_json::from_str(
        r#"{"is_blueprint_copy":true,"is_singleton":true,"item_id":1000000000001,
        "location_flag":"Hangar","location_id":60003760,"location_type":"station",
        "quantity":1,"type_id":691,"not_read_here":[1]}"#,
    )
    .unwrap();
    assert_eq!(
        read,
        Asset {
            item_id: 1_000_000_000_001,
            type_id: 691,
            quantity: 1,
            location_id: STATION,
            location_type: LocationType::Station,
            location_flag: "Hangar".to_string(),
            is_singleton: true,
            is_blueprint_copy: true,
        }
    );
    // A location type not known here, and flags that are not names, read and are kept apart.
    for (kind, flag, read_kind, read_flag) in [
        (
            "structure",
            "SomeNewFlag",
            LocationType::Unknown,
            "SomeNewFlag",
        ),
        ("item", "\u{1b}[2JHangar", LocationType::Item, ODD_FLAG),
        ("other", "", LocationType::Other, ODD_FLAG),
        (
            "solar_system",
            &"x".repeat(65),
            LocationType::SolarSystem,
            ODD_FLAG,
        ),
    ] {
        let record = asset_json(1, 34, 5, (2, kind), flag, false);
        let read: Asset = serde_json::from_value(record).unwrap();
        assert_eq!(read.location_type, read_kind);
        assert_eq!(read.location_flag, read_flag);
        assert!(!read.is_blueprint_copy, "false where it is left out");
    }
    let mut odd = asset_json(1, 34, 5, (2, "station"), "Hangar", false);
    odd["location_flag"] = serde_json::json!(4);
    odd["location_type"] = serde_json::json!(null);
    let read: Asset = serde_json::from_value(odd).unwrap();
    assert_eq!(
        (read.location_type, read.location_flag.as_str()),
        (LocationType::Unknown, ODD_FLAG)
    );
}

#[test]
fn a_record_without_a_required_field_does_not_read() {
    for field in [
        "item_id",
        "type_id",
        "quantity",
        "location_id",
        "location_type",
        "location_flag",
        "is_singleton",
    ] {
        let mut record = asset_json(1, 34, 5, (STATION, "station"), "Hangar", false);
        record.as_object_mut().unwrap().remove(field);
        assert!(
            serde_json::from_value::<Asset>(record).is_err(),
            "{field} is required"
        );
    }
}

#[tokio::test]
async fn every_page_is_read_with_the_token_and_each_says_when_it_expires() {
    let server = serve(three_pages()).await;
    let client = client(&server.base, None, 0);
    let before = crate::esi::unix_now();
    let read = character_assets(&client, 7, "the-token", Freshness::Cached)
        .await
        .unwrap();
    let items: Vec<i64> = read.assets.iter().map(|asset| asset.item_id).collect();
    assert_eq!(items, [1, 2, 3]);
    assert_eq!(read.pages, 3);
    assert!(read.complete() && !read.mixed() && read.said().is_empty());
    let numbers: Vec<u32> = read.read.iter().map(|page| page.number).collect();
    assert_eq!(numbers, [1, 2, 3]);
    for page in &read.read {
        assert_eq!(page.modified, Some(1_700_000_000));
        assert_eq!(page.records, 1);
        assert!(
            (before + 3599..=crate::esi::unix_now() + 3601).contains(&page.expires),
            "{} from Expires",
            page.expires
        );
    }
    let requests = server.requests();
    assert_eq!(requests.len(), 3);
    for request in &requests {
        assert_eq!(request.method, "GET");
        assert!(request.target.starts_with("/characters/7/assets/?page="));
        assert_eq!(
            request.headers.get("authorization").map(String::as_str),
            Some("Bearer the-token")
        );
    }
}

#[tokio::test]
async fn a_page_that_fails_is_said_and_the_others_are_read() {
    let mut stand_in = three_pages();
    stand_in.failing = vec![(2, 404)];
    let server = serve(stand_in).await;
    let read = character_assets(
        &client(&server.base, None, 0),
        7,
        "the-token",
        Freshness::Cached,
    )
    .await
    .unwrap();
    let items: Vec<i64> = read.assets.iter().map(|asset| asset.item_id).collect();
    assert_eq!(items, [1, 3]);
    assert!(!read.complete());
    assert_eq!(read.failed.len(), 1);
    assert_eq!(read.failed[0].0, 2);
    assert_eq!(read.unasked, 0);
    let said = read.said();
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].starts_with("page 2 of 3 failed: "), "{said:?}");
    assert!(said[0].contains("404"), "{said:?}");
}

#[tokio::test]
async fn after_a_page_that_esi_does_not_answer_the_rest_are_not_asked_for() {
    let record = |item: i64| {
        vec![asset_json(
            item,
            34,
            1,
            (STATION, "station"),
            "Hangar",
            false,
        )]
    };
    let mut stand_in = test_server::Assets::new(7, "t", (1..=5).map(record).collect::<Vec<_>>());
    stand_in.failing = vec![(2, 503)];
    let server = serve(stand_in).await;
    let read = character_assets(&client(&server.base, None, 0), 7, "t", Freshness::Cached)
        .await
        .unwrap();
    assert_eq!(read.assets.len(), 1);
    assert_eq!(read.unasked, 3);
    assert_eq!(server.requests().len(), 2, "pages 1 and 2 alone");
    let said = read.said();
    assert!(
        said.iter()
            .any(|line| line == "3 of 5 pages were not asked for"),
        "{said:?}"
    );
}

#[tokio::test]
async fn a_first_page_that_fails_is_the_error_and_a_wrong_token_is_refused() {
    let server = serve(three_pages()).await;
    let client = client(&server.base, None, 0);
    let error = character_assets(&client, 7, "another-token", Freshness::Cached)
        .await
        .unwrap_err();
    assert!(
        matches!(error, EsiError::Esi { status: 401, .. }),
        "{error}"
    );
    let error = character_assets(&client, 8, "the-token", Freshness::Cached)
        .await
        .unwrap_err();
    assert!(
        matches!(error, EsiError::Esi { status: 403, .. }),
        "{error}"
    );
    assert_eq!(server.requests().len(), 2, "no later page asked for");
}

#[tokio::test]
async fn a_page_with_a_record_that_does_not_read_fails_alone() {
    let mut stand_in = three_pages();
    let mut broken = asset_json(9, 34, 1, (STATION, "station"), "Hangar", false);
    broken.as_object_mut().unwrap().remove("quantity");
    stand_in.pages[1].push(broken);
    let server = serve(stand_in).await;
    let read = character_assets(
        &client(&server.base, None, 0),
        7,
        "the-token",
        Freshness::Cached,
    )
    .await
    .unwrap();
    assert_eq!(read.assets.len(), 2);
    assert!(matches!(read.failed[..], [(2, EsiError::Deserialize(_))]));
}

#[tokio::test]
async fn pages_from_different_times_are_said() {
    let mut stand_in = three_pages();
    stand_in.modified_at = vec![(3, 1_700_000_300)];
    let server = serve(stand_in).await;
    let read = character_assets(
        &client(&server.base, None, 0),
        7,
        "the-token",
        Freshness::Cached,
    )
    .await
    .unwrap();
    assert!(read.mixed());
    assert!(read.complete(), "every page was read");
    assert_eq!(
        read.said(),
        ["the pages are from different times, by their Last-Modified"]
    );
}

/// The answer's size is bounded as other listings' are: a count over [`MOST_PAGES`] is an error,
/// and no more than [`MOST_ASSET_PAGES`] pages are asked for.
#[tokio::test]
async fn the_pages_asked_for_are_bounded() {
    let server = Server::start(|request| {
        let pages = match request.target.contains("/characters/1/") {
            true => MOST_PAGES + 1,
            false => 1_000,
        };
        Reply::new(200, "[]").header("x-pages", pages)
    })
    .await;
    let client = client(&server.base, None, 0);
    let error = character_assets(&client, 1, "t", Freshness::Cached)
        .await
        .unwrap_err();
    assert!(matches!(error, EsiError::TooManyPages { .. }), "{error}");
    let read = character_assets(&client, 2, "t", Freshness::Cached)
        .await
        .unwrap();
    assert_eq!(read.pages, 1_000);
    assert_eq!(read.read.len(), MOST_ASSET_PAGES as usize);
    assert_eq!(read.unasked, 1_000 - MOST_ASSET_PAGES);
    assert_eq!(server.requests().len(), 1 + MOST_ASSET_PAGES as usize);
}

/// In memory only, as a character's location (chosen by the user on 2026-12-11): nothing is written
/// to the cache directory of a client that has one, a current page answers again without a request,
/// and one asked to be checked is asked for with its ETag, with the token.
#[tokio::test]
async fn the_pages_are_kept_in_memory_alone() {
    let server = serve(three_pages()).await;
    let dir = scratch_dir("esi_assets_memory");
    let client = client(&server.base, Some(&dir), 0);
    let first = character_assets(&client, 7, "the-token", Freshness::Cached)
        .await
        .unwrap();
    let again = character_assets(&client, 7, "the-token", Freshness::Cached)
        .await
        .unwrap();
    assert_eq!(first.assets, again.assets);
    assert_eq!(
        server.requests().len(),
        3,
        "the second read is the memory's"
    );
    // Another character's pages are asked for, not answered from these.
    let error = character_assets(&client, 8, "the-token", Freshness::Cached)
        .await
        .unwrap_err();
    assert!(
        matches!(error, EsiError::Esi { status: 403, .. }),
        "{error}"
    );
    let checked = character_assets(&client, 7, "the-token", Freshness::Revalidate)
        .await
        .unwrap();
    assert_eq!(checked.assets, first.assets);
    let requests = server.requests();
    assert_eq!(requests.len(), 7);
    for request in &requests[4..] {
        assert!(request.headers.contains_key("if-none-match"), "{request:?}");
        assert_eq!(
            request.headers.get("authorization").map(String::as_str),
            Some("Bearer the-token")
        );
    }
    assert_eq!(client.stats().not_modified, 3);
    assert!(!dir.exists(), "nothing written to the cache directory");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_character_id_in_a_text_is_masked() {
    assert_eq!(
        masked("GET https://esi.invalid/characters/2112000001/assets/?page=2 and /characters/x/"),
        "GET https://esi.invalid/characters/{character_id}/assets/?page=2 and /characters/x/"
    );
    assert_eq!(masked("/characters/"), "/characters/");
    assert_eq!(masked("no route"), "no route");
}

/// S2 and S3 of P19-2's review: what is said of a page names no character and no item, and is cut.
#[tokio::test]
async fn what_is_said_of_a_failed_page_names_no_character_and_no_item() {
    let closed = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", closed.local_addr().unwrap());
    drop(closed);
    let error = character_assets(
        &client(&base, None, 0),
        2_112_000_001,
        "t",
        Freshness::Cached,
    )
    .await
    .unwrap_err();
    let said = problem(&error);
    assert!(matches!(error, EsiError::Http(_)), "{error:?}");
    assert!(
        error.to_string().contains("2112000001"),
        "the error itself names it"
    );
    assert!(
        !said.contains("2112000001") && !said.contains("http://"),
        "{said}"
    );
    let read = serde_json::from_str::<Vec<Asset>>(r#"[{"item_id":1000000000777,"type_id":"x"}]"#);
    let said = problem(&EsiError::Deserialize(read.unwrap_err()));
    assert!(
        said.starts_with("the answer does not read: a field is missing"),
        "{said}"
    );
    assert!(!said.contains("1000000000777"), "{said}");
    let long = EsiError::Esi {
        status: 500,
        message: format!("/characters/2112000001/ \u{1b}[2J{}", "x".repeat(2_000_000)),
    };
    let said = problem(&long);
    assert!(said.chars().count() <= 403, "{}", said.len());
    assert!(
        said.contains("/characters/{character_id}/ \u{fffd}[2J"),
        "{said}"
    );
}

/// The token goes to ESI alone: a redirect is not followed, and nothing goes over `http://` but to
/// the stand-in that tests opt out for.
#[tokio::test]
async fn the_token_follows_no_redirect_and_needs_https() {
    let server = Server::start(|request| match request.target.starts_with("/elsewhere/") {
        true => Reply::new(200, "[]"),
        false => Reply::new(307, "").header("location", "/elsewhere/"),
    })
    .await;
    let error = character_assets(&client(&server.base, None, 0), 7, "t", Freshness::Cached)
        .await
        .unwrap_err();
    assert!(
        matches!(error, EsiError::Esi { status: 307, .. }),
        "{error}"
    );
    assert_eq!(server.requests().len(), 1, "not followed");
    let https_only = EsiClient::new(EsiConfig {
        base_url: server.base.clone(),
        retries: 0,
        ..EsiConfig::default()
    });
    assert!(
        character_assets(&https_only, 7, "t", Freshness::Cached)
            .await
            .is_err()
    );
    assert_eq!(server.requests().len(), 1, "nothing sent over http");
}
