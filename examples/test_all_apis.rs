#![allow(clippy::pedantic, clippy::nursery)]
//! Calls the Files, Moderations, Vector Stores and audio APIs with your key

mod common;
mod tests;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let api_key = common::try_get_api_key()?;
    tests::core_tests::print_test_header();

    tests::core_tests::run_core_api_tests(&api_key).await?;
    tests::core_tests::run_vector_store_tests(&api_key).await?;
    tests::core_tests::run_specialized_api_tests(&api_key).await?;

    tests::core_tests::print_test_footer();
    Ok(common::finish()?)
}
