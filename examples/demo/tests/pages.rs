use laravel::Application;
use laravel::testing::MakesHttpRequests;

#[laravel::test]
async fn the_user_page_has_the_users_props(app: Application) {
    app.get("/users/1")
        .header("x-inertia", "true")
        .header("x-inertia-version", "1")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Users/Show")
        .equals(
            "user",
            serde_json::json!({ "id": 1, "name": "Taylor", "email": "taylor@example.com" }),
        );
}

#[laravel::test]
async fn an_unknown_user_is_not_found(app: Application) {
    app.get("/users/99")
        .header("x-inertia", "true")
        .header("x-inertia-version", "1")
        .await
        .assert_not_found();
}

#[laravel::test]
async fn every_page_has_the_shared_props(app: Application) {
    app.get("/users/create")
        .header("x-inertia", "true")
        .header("x-inertia-version", "1")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Users/Create")
        .equals("app_name", laravel::config().app.name.clone())
        .equals("users_count", 2);
}

#[laravel::test]
async fn invalid_input_comes_back_as_errors_keyed_by_field(app: Application) {
    app.post("/users")
        .header("x-inertia", "true")
        .header("x-inertia-version", "1")
        .from("/users/create")
        .json(serde_json::json!({ "name": "", "email": "not an email" }))
        // `json` sets `Accept: application/json`; Inertia sends this instead.
        .header("accept", "text/html, application/xhtml+xml")
        .follow_redirects()
        .await
        .assert_inertia()
        .component("Users/Create")
        .has("errors.name")
        .has("errors.email");
}

#[laravel::test]
async fn creating_a_user_flashes_a_toast(app: Application) {
    app.post("/users")
        .header("x-inertia", "true")
        .header("x-inertia-version", "1")
        .from("/users/create")
        .json(serde_json::json!({ "name": "Nuno", "email": "nuno@example.com" }))
        // `json` sets `Accept: application/json`; Inertia sends this instead.
        .header("accept", "text/html, application/xhtml+xml")
        .follow_redirects()
        .await
        .assert_inertia()
        .component("Users/Show")
        .flash("toast", "Created Nuno.");
}

#[laravel::test]
async fn the_index_defers_its_statistics(app: Application) {
    let page = app
        .get("/users")
        .header("x-inertia", "true")
        .header("x-inertia-version", "1")
        .await
        .assert_ok()
        .assert_inertia();

    page.component("Users/Index")
        .has_count("users", 2)
        .missing("stats")
        .deferred("default", &["stats"]);

    page.load_deferred_props().await.equals(
        "stats",
        serde_json::json!({ "total": 2, "domains": ["example.com"] }),
    );
}
