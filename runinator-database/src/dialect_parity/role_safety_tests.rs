//! Owner quorum behavior shared by all SQL dialects.
use super::*;
use runinator_models::{
    orgs::OrgRole,
    rbac::{Role, ScopeKind, ScopeRef},
};

pub(super) async fn enabled_owner_quorum<T: DatabaseImpl>(db: &T) {
    let user = db
        .create_user("quorum-owner".into(), None, None)
        .await
        .unwrap()
        .id
        .unwrap();
    let org = db
        .create_org("Quorum".into(), "quorum".into())
        .await
        .unwrap()
        .id
        .unwrap();
    let scope = ScopeRef::new(ScopeKind::Organization, Some(org)).unwrap();
    let service = db
        .create_service_account("quorum-service".into(), None)
        .await
        .unwrap();
    for (kind, id) in [
        (PrincipalKind::User, user),
        (PrincipalKind::Service, service.id),
    ] {
        db.upsert_role_assignment(kind, id, scope, Role::Organization(OrgRole::Owner), None)
            .await
            .unwrap();
    }
    db.update_user(user, None, Some(true)).await.unwrap();
    assert!(
        db.set_service_account_disabled(service.id, true)
            .await
            .is_err()
    );
    assert!(
        db.upsert_role_assignment(
            PrincipalKind::Service,
            service.id,
            scope,
            Role::Organization(OrgRole::Member),
            None
        )
        .await
        .is_err()
    );
    assert!(
        db.delete_role_assignment(PrincipalKind::Service, service.id, scope)
            .await
            .is_err()
    );
    db.update_user(user, None, Some(false)).await.unwrap();
    db.upsert_role_assignment(
        PrincipalKind::Service,
        service.id,
        scope,
        Role::Organization(OrgRole::Member),
        None,
    )
    .await
    .unwrap();
    assert!(db.update_user(user, None, Some(true)).await.is_err());
    assert!(db.delete_user(user).await.is_err());
    assert!(
        db.delete_role_assignment(PrincipalKind::User, user, scope)
            .await
            .is_err()
    );
    assert!(
        db.upsert_role_assignment(
            PrincipalKind::User,
            user,
            scope,
            Role::Organization(OrgRole::Member),
            None
        )
        .await
        .is_err()
    );
    db.upsert_role_assignment(
        PrincipalKind::Service,
        service.id,
        scope,
        Role::Organization(OrgRole::Owner),
        None,
    )
    .await
    .unwrap();
    db.delete_user(user).await.unwrap();
    assert!(
        db.set_service_account_disabled(service.id, true)
            .await
            .is_err()
    );
    db.delete_org(org).await.unwrap();
}
