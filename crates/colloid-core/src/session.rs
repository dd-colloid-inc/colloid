//! Session management for Colloid.

use std::sync::Arc;

use dashmap::DashMap;
use uuid::Uuid;

use crate::protocol::ServerCapabilities;
use crate::{CoreError, Result};

/// Unique session identifier.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SessionId(pub String);

impl SessionId {
    pub fn new() -> Self {
        Self(Uuid::new_v4().to_string())
    }
}

impl Default for SessionId {
    fn default() -> Self {
        Self::new()
    }
}

/// Client session state.
#[derive(Debug)]
pub struct Session {
    pub id: SessionId,
    pub capabilities: ServerCapabilities,
}

impl Session {
    pub fn new() -> Self {
        Self {
            id: SessionId::new(),
            capabilities: ServerCapabilities::default(),
        }
    }
}

impl Default for Session {
    fn default() -> Self {
        Self::new()
    }
}

/// Manages active sessions.
pub struct SessionManager {
    sessions: DashMap<String, Arc<Session>>,
}

impl SessionManager {
    pub fn new() -> Self {
        Self {
            sessions: DashMap::new(),
        }
    }

    pub fn create(&self) -> Arc<Session> {
        let session = Arc::new(Session::new());
        self.sessions.insert(session.id.0.clone(), session.clone());
        session
    }

    pub fn get(&self, id: &str) -> Result<Arc<Session>> {
        self.sessions
            .get(id)
            .map(|s| s.clone())
            .ok_or_else(|| CoreError::SessionNotFound(id.to_string()))
    }

    pub fn remove(&self, id: &str) -> Option<Arc<Session>> {
        self.sessions.remove(id).map(|(_, s)| s)
    }

    pub fn count(&self) -> usize {
        self.sessions.len()
    }
}

impl Default for SessionManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_session_lifecycle() {
        let manager = SessionManager::new();
        let session = manager.create();
        assert!(manager.get(&session.id.0).is_ok());
        assert_eq!(manager.count(), 1);

        manager.remove(&session.id.0);
        assert!(manager.get(&session.id.0).is_err());
    }
}
