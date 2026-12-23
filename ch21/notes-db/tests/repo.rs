use notes_db::{NoteRepo, RepoError, connect_memory};

fn tags(list: &[&str]) -> Vec<String> {
    list.iter().map(|t| t.to_string()).collect()
}

async fn repo() -> NoteRepo {
    NoteRepo::new(connect_memory().await.expect("in-memory database"))
}

#[tokio::test]
async fn create_and_get_round_trip() {
    let repo = repo().await;
    let note = repo
        .create(
            "Restock mugs",
            "Order 200",
            &tags(&["work", "purchasing", "work"]),
        )
        .await
        .unwrap();
    assert_eq!(note.id, 1);
    assert_eq!(note.tags, ["purchasing", "work"]); // sorted, duplicate ignored
    assert_eq!(repo.get(1).await.unwrap(), note);
    assert!(note.created_at.ends_with('Z'));
}

#[tokio::test]
async fn list_filters_by_tag() {
    let repo = repo().await;
    repo.create("A", "", &tags(&["work"])).await.unwrap();
    repo.create("B", "", &tags(&["home"])).await.unwrap();
    repo.create("C", "", &tags(&["work", "urgent"]))
        .await
        .unwrap();

    let work = repo.list(Some("work"), 50).await.unwrap();
    let titles: Vec<&str> = work.iter().map(|n| n.title.as_str()).collect();
    assert_eq!(titles, ["A", "C"]);
    assert_eq!(repo.list(None, 2).await.unwrap().len(), 2);
}

#[tokio::test]
async fn failed_replace_changes_nothing() {
    let repo = repo().await;
    let original = repo
        .create("Original", "body", &tags(&["keep"]))
        .await
        .unwrap();

    // The UPDATE and the tag DELETE succeed; inserting "" violates the
    // CHECK constraint, so the whole transaction must roll back.
    let result = repo
        .replace(original.id, "Changed", "new body", &tags(&["ok", ""]))
        .await;
    assert!(matches!(result, Err(RepoError::Db(_))));
    assert_eq!(repo.get(original.id).await.unwrap(), original);
}

#[tokio::test]
async fn database_rejects_invalid_titles() {
    let repo = repo().await;
    let too_long = "x".repeat(201);
    assert!(repo.create("", "", &[]).await.is_err());
    assert!(repo.create(&too_long, "", &[]).await.is_err());
}

#[tokio::test]
async fn delete_cascades_to_tags_and_reports_missing() {
    let repo = repo().await;
    let note = repo.create("Temp", "", &tags(&["a", "b"])).await.unwrap();
    assert_eq!(repo.count_tags().await.unwrap(), 2);

    repo.delete(note.id).await.unwrap();
    assert_eq!(repo.count_tags().await.unwrap(), 0);
    assert!(matches!(
        repo.delete(note.id).await,
        Err(RepoError::NotFound(_))
    ));
    assert!(matches!(
        repo.get(note.id).await,
        Err(RepoError::NotFound(_))
    ));
}
