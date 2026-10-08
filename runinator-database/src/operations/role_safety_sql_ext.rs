use super::*;
use runinator_models::auth::PrincipalKind;

pub(super) trait RoleSafetySqlExt: SqlBackend {
    async fn lock_principal_scopes(
        &self,
        conn: &mut <Self::Db as Database>::Connection,
        kind: PrincipalKind,
        id: Uuid,
    ) -> Result<(), sqlx::Error>;
    async fn lock_role_scope(
        &self,
        conn: &mut <Self::Db as Database>::Connection,
        key: &str,
    ) -> Result<(), sqlx::Error>;
    async fn orphaned_role_scopes(
        &self,
        conn: &mut <Self::Db as Database>::Connection,
        kind: PrincipalKind,
        id: Uuid,
    ) -> Result<i64, sqlx::Error>;
    async fn enabled_role_holders(
        &self,
        conn: &mut <Self::Db as Database>::Connection,
        key: &str,
        role: &str,
        kind: PrincipalKind,
    ) -> Result<i64, sqlx::Error>;
}

impl<B> RoleSafetySqlExt for B
where
    B: SqlBackend,
    for<'q> bool: Encode<'q, B::Db> + Type<B::Db>,
    for<'q> Uuid: Encode<'q, B::Db> + Type<B::Db>,
    for<'q> &'q str: Encode<'q, B::Db> + Type<B::Db>,
    for<'r> i64: Decode<'r, B::Db> + Type<B::Db>,
    usize: ColumnIndex<<B::Db as Database>::Row>,
    <B::Db as Database>::Arguments: IntoArguments<B::Db>,
    for<'c> &'c mut <B::Db as Database>::Connection: Executor<'c, Database = B::Db>,
{
    async fn lock_principal_scopes(
        &self,
        conn: &mut <Self::Db as Database>::Connection,
        kind: PrincipalKind,
        id: Uuid,
    ) -> Result<(), sqlx::Error> {
        let predicate = "scope_key IN (SELECT scope_key FROM role_assignments WHERE principal_kind = ? AND principal_id = ?)";
        if self.dialect() == SqlDialect::Sqlite {
            sqlx::query(&self.render(&format!(
                "UPDATE role_assignments SET updated_at = updated_at WHERE {predicate}"
            )))
            .bind(kind.as_str())
            .bind(id)
            .execute(conn)
            .await?;
        } else {
            sqlx::query(&self.render(&format!(
                "SELECT principal_id FROM role_assignments WHERE {predicate} FOR UPDATE"
            )))
            .bind(kind.as_str())
            .bind(id)
            .fetch_all(conn)
            .await?;
        }
        Ok(())
    }

    async fn lock_role_scope(
        &self,
        conn: &mut <Self::Db as Database>::Connection,
        key: &str,
    ) -> Result<(), sqlx::Error> {
        if self.dialect() == SqlDialect::Sqlite {
            sqlx::query(
                &self.render(
                    "UPDATE role_assignments SET updated_at = updated_at WHERE scope_key = ?",
                ),
            )
            .bind(key)
            .execute(conn)
            .await?;
        } else {
            sqlx::query(&self.render(
                "SELECT principal_id FROM role_assignments WHERE scope_key = ? FOR UPDATE",
            ))
            .bind(key)
            .fetch_all(conn)
            .await?;
        }
        Ok(())
    }

    async fn orphaned_role_scopes(
        &self,
        conn: &mut <Self::Db as Database>::Connection,
        kind: PrincipalKind,
        id: Uuid,
    ) -> Result<i64, sqlx::Error> {
        // Losing a human platform admin requires another human; owners may be users or services.
        sqlx::query_scalar(&self.render(
            "SELECT COUNT(*) FROM role_assignments target WHERE target.principal_kind = ? AND target.principal_id = ? \
             AND ((target.scope_key = 'platform' AND target.role = 'admin') OR (target.scope_key <> 'platform' AND target.role = 'owner')) \
             AND NOT EXISTS (SELECT 1 FROM role_assignments other WHERE other.scope_key = target.scope_key \
               AND other.role = target.role AND (? = false OR target.scope_key <> 'platform' OR other.principal_kind = 'user') \
               AND (other.principal_kind <> target.principal_kind OR other.principal_id <> target.principal_id) AND (\
                 (other.principal_kind = 'user' AND EXISTS (SELECT 1 FROM users u WHERE u.id = other.principal_id AND u.disabled = ?)) OR \
                 (other.principal_kind = 'service' AND EXISTS (SELECT 1 FROM service_accounts s WHERE s.id = other.principal_id AND s.disabled = ?))))"
        )).bind(kind.as_str()).bind(id).bind(kind == PrincipalKind::User).bind(false).bind(false)
          .fetch_one(conn).await
    }

    async fn enabled_role_holders(
        &self,
        conn: &mut <Self::Db as Database>::Connection,
        key: &str,
        role: &str,
        kind: PrincipalKind,
    ) -> Result<i64, sqlx::Error> {
        sqlx::query_scalar(&self.render(
            "SELECT COUNT(*) FROM role_assignments r WHERE scope_key = ? AND role = ? AND (? = false OR r.principal_kind = 'user') AND (\
             (r.principal_kind = 'user' AND EXISTS (SELECT 1 FROM users u WHERE u.id = r.principal_id AND u.disabled = ?)) OR \
             (r.principal_kind = 'service' AND EXISTS (SELECT 1 FROM service_accounts s WHERE s.id = r.principal_id AND s.disabled = ?)))"
        )).bind(key).bind(role).bind(key == "platform" && kind == PrincipalKind::User).bind(false).bind(false)
          .fetch_one(conn).await
    }
}

pub(super) fn protected_role(key: &str, role: &str) -> bool {
    (key == "platform" && role == "admin") || (key != "platform" && role == "owner")
}
