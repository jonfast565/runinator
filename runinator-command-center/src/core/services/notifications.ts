import { errorMessage } from "../utils/format";
import { defaultApi, type NotificationsApi } from "../api/ports/notifications";

import type {
  JsonValue,
  NewNotificationPolicy,
  Notification,
  NotificationPolicy,
} from "../domain/models";
import { createStore } from "./event-bus";
import type { AppService } from "./app";

export interface NotificationsState {
  notifications: Notification[];
  unreadOnly: boolean;
  policies: NotificationPolicy[];
}

export function createNotificationsService(app: AppService, api: NotificationsApi = defaultApi) {
  const store = createStore<NotificationsState>({
    notifications: [],
    unreadOnly: false,
    policies: [],
  });

  function unreadCount(): number {
    return store.getState().notifications.filter((notification) => !notification.read_at).length;
  }

  const service = {
    ...store,
    unreadCount,
    setUnreadOnly(value: boolean) {
      store.setState((state) => ({ ...state, unreadOnly: value }));
    },
    async refreshNotifications() {
      const { unreadOnly } = store.getState();
      const notifications = await app
        .runOperation("Loading notifications", () => api.fetchNotifications({ unreadOnly }), {
          retryable: true,
        })
        .catch(() => []);
      store.setState((state) => ({ ...state, notifications }));
    },
    clearNotifications() {
      store.setState((state) => ({ ...state, notifications: [] }));
    },
    async markRead(id: string) {
      await app
        .runOperation("Marking notification read", () => api.markNotificationRead(id))
        .catch((error: unknown) => {
          app.setError(errorMessage(error));
        });
      await service.refreshNotifications();
    },
    async markAllRead() {
      await app
        .runOperation("Marking all notifications read", () => api.markAllNotificationsRead())
        .catch((error: unknown) => {
          app.setError(errorMessage(error));
        });
      await service.refreshNotifications();
    },
    async remove(id: string) {
      await app
        .runOperation("Dismissing notification", () => api.deleteNotification(id))
        .catch((error: unknown) => {
          app.setError(errorMessage(error));
        });
      store.setState((state) => ({
        ...state,
        notifications: state.notifications.filter((notification) => notification.id !== id),
      }));
      await service.refreshNotifications();
    },
    async applyAction(notificationId: string, actionId: string, input: JsonValue | null) {
      try {
        await app.runOperation("Applying notification action", () =>
          api.applyNotificationAction(notificationId, actionId, input),
        );
      } catch (error: unknown) {
        app.setError(errorMessage(error));
        return false;
      }

      await service.refreshNotifications();
      return true;
    },
    async refreshPolicies() {
      const policies = await app
        .runOperation("Loading notification policies", () => api.fetchNotificationPolicies(), {
          retryable: true,
        })
        .catch(() => []);
      store.setState((state) => ({ ...state, policies }));
    },
    async savePolicy(policy: NewNotificationPolicy, policyId?: string) {
      // a validation rejection from the backend is the useful signal here (an unroutable channel or
      // a threshold-less duration event), so surface it rather than silently swallowing it.
      try {
        await app.runOperation("Saving notification policy", () =>
          policyId
            ? api.updateNotificationPolicy(policyId, policy)
            : api.createNotificationPolicy(policy),
        );
      } catch (error: unknown) {
        app.setError(errorMessage(error));
        return false;
      }

      await service.refreshPolicies();

      return true;
    },
    async removePolicy(policyId: string) {
      try {
        await app.runOperation("Deleting notification policy", () =>
          api.deleteNotificationPolicy(policyId),
        );
      } catch (error: unknown) {
        app.setError(errorMessage(error));
        return false;
      }

      await service.refreshPolicies();

      return true;
    },
    async removeAllRead() {
      const readIds = store
        .getState()
        .notifications.filter((notification) => notification.read_at)
        .map((notification) => notification.id);

      if (!readIds.length) {
        return;
      }

      await app
        .runOperation("Dismissing read notifications", async () => {
          for (const notificationId of readIds) {
            await api.deleteNotification(notificationId);
          }
        })
        .catch((error: unknown) => {
          app.setError(errorMessage(error));
        });
      await service.refreshNotifications();
    },
  };

  return service;
}

export type NotificationsService = ReturnType<typeof createNotificationsService>;
