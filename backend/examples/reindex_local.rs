//! Offline maintenance. Dry run unless --apply. Stop writes during the cutover.
use hastag_api::{
    application::{
        services::persona::{PersonaAI, PersonaIndex},
        usecases::persona::embedding_texts,
    },
    domain::persona::Persona,
    infrastructure::persona::{
        local::{LocalPersonaAI, MODEL},
        PersonaStore,
    },
    store::Store,
};
use sea_orm::{ConnectionTrait, Database, Statement};
use serde_json::{json, Value};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let apply = std::env::args().any(|a| a == "--apply");
    let url = std::env::var("DATABASE_URL")?;
    let db = Database::connect(&url).await?;
    let index = if apply {
        Some(PersonaStore::new(Store::connect(&url).await?))
    } else {
        None
    };
    let mut cursor = String::new();
    let mut count = 0;
    loop {
        let rows=db.query_all(Statement::from_sql_and_values(db.get_database_backend(),
            "SELECT owner,data FROM persona_profiles WHERE owner>$1 AND embedding_model<>$2 ORDER BY owner LIMIT 100",
            [cursor.clone().into(),MODEL.into()])).await?;
        if rows.is_empty() {
            break;
        }
        for row in rows {
            cursor = row.try_get("", "owner")?;
            let mut record: Value = serde_json::from_str(&row.try_get::<String>("", "data")?)?;
            let mut persona: Persona = serde_json::from_value(record["persona"].clone())?;
            persona
                .self_profile
                .discovered_attributes
                .retain(|a| a.dimension != "birth_chart");
            let vectors = LocalPersonaAI
                .embeddings(&embedding_texts(&persona)?)
                .await?;
            if let Some(index) = &index {
                record["mode"] = json!("local");
                record["embedding_model"] = json!(MODEL);
                index
                    .publish(&cursor, &record, &vectors[0], &vectors[1])
                    .await?;
            }
            count += 1;
        }
    }
    println!("profiles={count} applied={apply} model={MODEL}");
    Ok(())
}
