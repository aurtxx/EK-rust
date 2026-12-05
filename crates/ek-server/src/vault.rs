use std::collections::HashMap;
use tokio::sync::RwLock;
use uuid::Uuid;

#[derive(Default)]
pub struct AnswerKeyVault {
    unlocked_keys: RwLock<HashMap<Uuid, String>>,
}

impl AnswerKeyVault {
    pub async fn unlock_exam(&self, exam_id: Uuid, key_material: String) {
        self.unlocked_keys.write().await.insert(exam_id, key_material);
    }

    pub async fn is_unlocked(&self, exam_id: Uuid) -> bool {
        self.unlocked_keys.read().await.contains_key(&exam_id)
    }

    pub async fn lock_exam(&self, exam_id: Uuid) {
        self.unlocked_keys.write().await.remove(&exam_id);
    }
}
