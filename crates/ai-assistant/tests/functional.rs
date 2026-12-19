#[test]
fn local_model_responds_when_configured() {
    if let Ok(model) = std::env::var("KUTILITIES_TEST_OLLAMA_MODEL") {
        let server = kutilities_ai_assistant::LocalServer::default();
        server.start().unwrap();
        assert!(kutilities_ai_assistant::models().unwrap().contains(&model));
        let response =
            kutilities_ai_assistant::ask(&model, "Reply with a single word: hello").unwrap();
        assert!(!response.trim().is_empty());
    }
}

#[test]
fn starts_and_stops_managed_server_when_configured() {
    if std::env::var_os("KUTILITIES_TEST_OLLAMA_SERVER").is_some() {
        let server = kutilities_ai_assistant::LocalServer::default();
        server.start().unwrap();
        assert!(server.status().online);
        assert!(!kutilities_ai_assistant::models().unwrap().is_empty());
        if server.status().managed {
            server.stop().unwrap();
        }
    }
}
