use std::collections::HashSet;
use std::sync::{Arc, Mutex};

use uuid::Uuid;

/**
 * Only one mutating operation can execute against a particular application at a time
 */
#[derive(Clone, Default)]
pub struct AppOperationCoordinator {
    /**currently active operation */
    active: Arc<Mutex<HashSet<Uuid>>>,
}

/**
 * Exclusive access to one application, released when dropped. Get one from
 * [`AppOperationCoordinator::try_acquire`].
 */
#[must_use]
pub struct OperationPermit {
    app_id: Uuid,
    active: Arc<Mutex<HashSet<Uuid>>>,
}

impl AppOperationCoordinator {
    /** Creates an operation coordinator. */
    pub fn new() -> Self {
        Self::default()
    }

    /**
     * Attempts to acquire exclusive access to an application.
     * Returns `None` if another operation is already active.
     */
    pub fn try_acquire(&self, app_id: Uuid) -> Option<OperationPermit> {
        let mut active = self.active.lock().unwrap();

        if !active.insert(app_id) {
            return None;
        }

        Some(OperationPermit {
            app_id,
            active: Arc::clone(&self.active),
        })
    }

    /**report whether or not the operation lock is busy or not */
    pub fn is_busy(&self, app_id: Uuid) -> bool {
        self.active.lock().unwrap().contains(&app_id)
    }
}

impl Drop for OperationPermit {
    fn drop(&mut self) {
        self.active.lock().unwrap().remove(&self.app_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prevents_concurrent_operations_on_same_app() {
        let coordinator = AppOperationCoordinator::new();
        let app_id = Uuid::new_v4();

        let permit = coordinator.try_acquire(app_id).unwrap();
        assert!(coordinator.try_acquire(app_id).is_none());

        drop(permit);
        assert!(coordinator.try_acquire(app_id).is_some());
    }

    #[test]
    fn allows_operations_on_different_apps() {
        let coordinator = AppOperationCoordinator::new();

        let first = coordinator.try_acquire(Uuid::new_v4());
        let second = coordinator.try_acquire(Uuid::new_v4());

        assert!(first.is_some());
        assert!(second.is_some());
    }

    #[test]
    fn cloned_coordinators_share_state() {
        let coordinator = AppOperationCoordinator::new();
        let other = coordinator.clone();
        let app_id = Uuid::new_v4();

        let _permit = coordinator.try_acquire(app_id).unwrap();
        assert!(other.try_acquire(app_id).is_none());
    }

    #[test]
    fn releases_permit_when_scope_ends() {
        let coordinator = AppOperationCoordinator::new();
        let app_id = Uuid::new_v4();

        {
            let _permit = coordinator.try_acquire(app_id).unwrap();
            assert!(coordinator.is_busy(app_id));
        }

        assert!(!coordinator.is_busy(app_id));
    }
}
