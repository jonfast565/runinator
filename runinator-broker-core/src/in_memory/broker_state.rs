#[allow(unused_imports)]
use super::*;

#[derive(Default)]
pub(super) struct BrokerState {
    pub(super) control_queue: VecDeque<ControlDelivery>,
    pub(super) control_inflight: HashMap<Uuid, Leased<ControlDelivery>>,
    pub(super) agent_queue: VecDeque<AgentDelivery>,
    pub(super) agent_inflight: HashMap<Uuid, Leased<AgentDelivery>>,
    pub(super) effect_queue: VecDeque<EffectDelivery>,
    pub(super) effect_inflight: HashMap<Uuid, Leased<EffectDelivery>>,
    pub(super) effect_dedupe: HashSet<String>,
    pub(super) effect_result_queue: VecDeque<EffectResultDelivery>,
    pub(super) effect_result_inflight: HashMap<Uuid, Leased<EffectResultDelivery>>,
    pub(super) effect_result_dedupe: HashSet<String>,
    pub(super) wake_queue: VecDeque<WakeDelivery>,
    pub(super) wake_inflight: HashMap<Uuid, Leased<WakeDelivery>>,
    pub(super) wake_dedupe: HashSet<String>,
    pub(super) ingress_queue: VecDeque<IngressDelivery>,
    pub(super) ingress_inflight: HashMap<Uuid, Leased<IngressDelivery>>,
    pub(super) ingress_dedupe: HashSet<String>,
}

impl BrokerState {
    pub(super) fn reclaim_expired_control(&mut self, now: Instant) {
        reclaim_expired(
            &mut self.control_inflight,
            &mut self.control_queue,
            now,
            redeliver_control,
        );
    }

    pub(super) fn reclaim_expired_agent(&mut self, now: Instant) {
        reclaim_expired(
            &mut self.agent_inflight,
            &mut self.agent_queue,
            now,
            redeliver_agent,
        );
    }

    /// drop queued controls that have gone stale: a control targeted at a replica that never
    /// returns has no consumer that can ever match it, and controls are immediate signals, so
    /// retaining one past the ttl only grows the queue (this broker also backs the long-lived
    /// http/TCP servers).
    pub(super) fn drop_stale_control(&mut self, now: chrono::DateTime<chrono::Utc>) {
        self.control_queue.retain(|delivery| {
            (now - delivery.enqueued_at).num_seconds() < crate::STALE_CONTROL_TTL_SECONDS
        });
    }

    pub(super) fn reclaim_expired_effects(
        &mut self,
        now: Instant,
        wall_now: chrono::DateTime<chrono::Utc>,
    ) {
        for id in expired_ids(&self.effect_inflight, now) {
            let Some(leased) = self.effect_inflight.remove(&id) else {
                continue;
            };

            if leased.delivery.is_expired_at(wall_now) {
                self.effect_dedupe.remove(&leased.delivery.dedupe_key);
                continue;
            }
            self.effect_queue
                .push_front(redeliver_effect(leased.delivery));
        }
    }

    pub(super) fn drop_expired_effects(&mut self, now: chrono::DateTime<chrono::Utc>) {
        let expired_dedupe: Vec<_> = self
            .effect_queue
            .iter()
            .filter(|delivery| delivery.is_expired_at(now))
            .map(|delivery| delivery.dedupe_key.clone())
            .collect();
        self.effect_queue
            .retain(|delivery| !delivery.is_expired_at(now));
        for dedupe_key in expired_dedupe {
            self.effect_dedupe.remove(&dedupe_key);
        }
    }

    pub(super) fn reclaim_expired_effect_results(&mut self, now: Instant) {
        reclaim_expired(
            &mut self.effect_result_inflight,
            &mut self.effect_result_queue,
            now,
            redeliver_effect_result,
        );
    }

    pub(super) fn reclaim_expired_wakes(&mut self, now: Instant) {
        reclaim_expired(
            &mut self.wake_inflight,
            &mut self.wake_queue,
            now,
            redeliver_wake,
        );
    }

    pub(super) fn reclaim_expired_ingress(&mut self, now: Instant) {
        reclaim_expired(
            &mut self.ingress_inflight,
            &mut self.ingress_queue,
            now,
            redeliver_ingress,
        );
    }
}

fn reclaim_expired<T>(
    inflight: &mut HashMap<Uuid, Leased<T>>,
    queue: &mut VecDeque<T>,
    now: Instant,
    redeliver: impl Fn(T) -> T,
) {
    for id in expired_ids(inflight, now) {
        let Some(leased) = inflight.remove(&id) else {
            continue;
        };
        queue.push_front(redeliver(leased.delivery));
    }
}
