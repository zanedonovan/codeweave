#[rocket::post("/other")]
pub fn post_users() -> &'static str { "other" }
