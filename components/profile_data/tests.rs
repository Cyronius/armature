/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use super::*;

fn open(directory: &Path, key: &FixedKey) -> ProfileData {
    ProfileData::open(directory.into(), Box::new(FixedKey(key.0.clone())))
}

fn login(origin: &str, username: &str, password: &str) -> LoginInput {
    LoginInput {
        origin: origin.into(),
        username: username.into(),
        password: password.into(),
        ..Default::default()
    }
}

#[test]
fn logins_are_listed_without_passwords_and_revealed_one_at_a_time() {
    let directory = tempfile::tempdir().unwrap();
    let key = FixedKey::generate().unwrap();
    let data = open(directory.path(), &key);

    let id = data
        .call(|stores| stores.add_login(login("https://example.com/sign-in", "ada", "hunter2")))
        .unwrap();
    let listed = data.call(|stores| stores.list_logins()).unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].origin, "https://example.com");
    assert_eq!(
        listed[0].form_action_origin.as_deref(),
        Some("https://example.com")
    );
    assert_eq!(listed[0].username, "ada");
    let json = serde_json::to_string(&listed).unwrap();
    assert!(
        !json.contains("hunter2"),
        "a list reply must not carry passwords: {json}"
    );

    let revealed = data
        .call(move |stores| stores.reveal_password(&id))
        .unwrap();
    assert_eq!(revealed, "hunter2");
}

#[test]
fn logins_are_checked_updated_and_deleted() {
    let directory = tempfile::tempdir().unwrap();
    let data = open(directory.path(), &FixedKey::generate().unwrap());

    assert!(matches!(
        data.call(|stores| stores.add_login(login("example.com", "ada", "x"))),
        Err(Error::Invalid(_))
    ));
    assert!(matches!(
        data.call(|stores| stores.add_login(login("https://example.com", "ada", ""))),
        Err(Error::Invalid(_))
    ));

    let id = data
        .call(|stores| stores.add_login(login("https://example.com", "ada", "one")))
        .unwrap();
    let same = id.clone();
    data.call(move |stores| stores.update_login(&same, login("https://example.com", "ada", "two")))
        .unwrap();
    let same = id.clone();
    assert_eq!(
        data.call(move |stores| stores.reveal_password(&same))
            .unwrap(),
        "two"
    );
    let same = id.clone();
    data.call(move |stores| stores.update_login(&same, login("https://example.com", "grace", "")))
        .unwrap();
    let same = id.clone();
    assert_eq!(
        data.call(move |stores| stores.reveal_password(&same))
            .unwrap(),
        "two"
    );
    assert_eq!(
        data.call(|stores| stores.list_logins()).unwrap()[0].username,
        "grace"
    );
    let same = id.clone();
    data.call(move |stores| stores.delete_login(&same)).unwrap();
    assert_eq!(
        data.call(move |stores| stores.delete_login(&id)),
        Err(Error::NotFound)
    );
    assert!(data.call(|stores| stores.list_logins()).unwrap().is_empty());
}

#[test]
fn cards_keep_no_security_code_and_list_without_numbers() {
    let directory = tempfile::tempdir().unwrap();
    let data = open(directory.path(), &FixedKey::generate().unwrap());

    assert!(matches!(
        data.call(|stores| stores.add_card(CardInput {
            number: "1234".into(),
            exp_month: 1,
            ..Default::default()
        })),
        Err(Error::Invalid(_))
    ));
    let id = data
        .call(|stores| {
            stores.add_card(CardInput {
                name: "Ada Lovelace".into(),
                number: "4111 1111 1111 1111".into(),
                exp_month: 12,
                exp_year: 2030,
            })
        })
        .unwrap();
    let cards = data.call(|stores| stores.list_cards()).unwrap();
    assert_eq!(
        cards,
        vec![SavedCard {
            id: id.clone(),
            name: "Ada Lovelace".into(),
            last_four: "1111".into(),
            exp_month: 12,
            exp_year: 2030,
            card_type: "visa".into(),
        }]
    );
    let same = id.clone();
    assert_eq!(
        data.call(move |stores| stores.reveal_card_number(&same))
            .unwrap(),
        "4111111111111111"
    );
    let same = id.clone();
    data.call(move |stores| {
        stores.update_card(
            &same,
            CardInput {
                name: "A. Lovelace".into(),
                exp_month: 1,
                exp_year: 2031,
                ..Default::default()
            },
        )
    })
    .unwrap();
    let same = id.clone();
    assert_eq!(
        data.call(move |stores| stores.reveal_card_number(&same))
            .unwrap(),
        "4111111111111111"
    );
    assert_eq!(
        data.call(|stores| stores.list_cards()).unwrap()[0].exp_year,
        2031
    );
    let cvv = data
        .call(move |stores| {
            Ok(stores
                .autofill
                .get_credit_card(id)
                .map_err(store_error)?
                .cc_cvv)
        })
        .unwrap();
    assert!(cvv.unwrap_or_default().is_empty());
}

#[test]
fn card_networks_are_recognised_from_the_number() {
    assert_eq!(card_type("4111111111111111"), "visa");
    assert_eq!(card_type("5555555555554444"), "mastercard");
    assert_eq!(card_type("2223003122003222"), "mastercard");
    assert_eq!(card_type("378282246310005"), "amex");
    assert_eq!(card_type("6011111111111117"), "discover");
    assert_eq!(card_type("3530111333300000"), "jcb");
    assert_eq!(card_type("30569309025904"), "diners");
    assert_eq!(card_type("2200000000000004"), "mir");
    assert_eq!(card_type("9999999999999999"), "");
}

#[test]
fn addresses_round_trip() {
    let directory = tempfile::tempdir().unwrap();
    let data = open(directory.path(), &FixedKey::generate().unwrap());
    let address = Address {
        name: "Ada Lovelace".into(),
        street_address: "12 St James's Square".into(),
        address_level2: "London".into(),
        country: "GB".into(),
        ..Default::default()
    };
    let saved = address.clone();
    let id = data.call(move |stores| stores.add_address(saved)).unwrap();
    let listed = data.call(|stores| stores.list_addresses()).unwrap();
    assert_eq!(
        listed,
        vec![Address {
            id: id.clone(),
            ..address
        }]
    );
    data.call(move |stores| stores.delete_address(&id)).unwrap();
    assert!(
        data.call(|stores| stores.list_addresses())
            .unwrap()
            .is_empty()
    );
}

#[test]
fn visits_are_suggested_and_pages_bookmarked_once() {
    let directory = tempfile::tempdir().unwrap();
    let data = open(directory.path(), &FixedKey::generate().unwrap());
    let url = Url::parse("https://servo.org/").unwrap();

    let visited = url.clone();
    data.call(move |stores| stores.record_visit(&visited, Some("Servo".into())))
        .unwrap();
    let suggestions = data.call(|stores| stores.suggest("serv", 5)).unwrap();
    assert!(
        suggestions
            .iter()
            .any(|found| found.url == "https://servo.org/")
    );

    let page = url.clone();
    data.call(move |stores| {
        stores.bookmark(&page, Some("Servo".into()))?;
        stores.bookmark(&page, Some("Servo".into()))?;
        assert_eq!(
            fetch_bookmarks_by_url(&stores.writer, &page).unwrap().len(),
            1
        );
        stores.unbookmark(&page)?;
        stores.is_bookmarked(&page)
    })
    .map(|bookmarked| assert!(!bookmarked))
    .unwrap();
}

#[test]
fn data_survives_reopening_with_the_same_key_only() {
    let directory = tempfile::tempdir().unwrap();
    let key = FixedKey::generate().unwrap();
    {
        let data = open(directory.path(), &key);
        data.call(|stores| stores.add_login(login("https://example.com", "ada", "hunter2")))
            .unwrap();
    }
    let data = open(directory.path(), &key);
    let id = data.call(|stores| stores.list_logins()).unwrap()[0]
        .id
        .clone();
    assert_eq!(
        data.call(move |stores| stores.reveal_password(&id))
            .unwrap(),
        "hunter2"
    );
    drop(data);

    let data = open(directory.path(), &FixedKey::generate().unwrap());
    let id = data.call(|stores| stores.list_logins());
    assert!(id.is_err(), "another key must not read the logins: {id:?}");
}

#[test]
fn a_store_that_cannot_open_refuses_every_job() {
    struct NoKey;
    impl KeyStore for NoKey {
        fn key(&self) -> Result<zeroize::Zeroizing<String>> {
            Err(Error::Key("the keyring is locked".into()))
        }
    }
    let directory = tempfile::tempdir().unwrap();
    let data = ProfileData::open(directory.path().into(), Box::new(NoKey));
    assert!(matches!(
        data.call(|stores| stores.list_logins()),
        Err(Error::Unavailable(_))
    ));
    assert!(!directory.path().join("logins.db").exists());
}
