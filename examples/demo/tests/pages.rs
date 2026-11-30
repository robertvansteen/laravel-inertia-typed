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
        .equals("user", serde_json::json!({ "id": 1, "name": "Taylor", "email": "taylor@example.com" }));
}

#[laravel::test]
async fn an_unknown_user_is_not_found(app: Application) {
    app.get("/users/99").header("x-inertia", "true").header("x-inertia-version", "1").await.assert_not_found();
}
