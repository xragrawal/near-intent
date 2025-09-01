use serde_json::json;

#[tokio::test]
async fn test_prediction_marketplace_deployment() -> Result<(), Box<dyn std::error::Error>> {
    // This is a basic integration test to ensure the contract can be deployed
    let contract_wasm = near_workspaces::compile_project("./").await?;
    
    let sandbox = near_workspaces::sandbox().await?;
    let contract = sandbox.dev_deploy(&contract_wasm).await?;
    
    // Simple test to verify contract deployed successfully
    assert!(contract.id().to_string().contains(".test.near"));
    
    println!("Prediction marketplace contract deployed successfully: {}", contract.id());
    Ok(())
}

