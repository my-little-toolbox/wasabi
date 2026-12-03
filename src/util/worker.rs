//! Fils d'arrière-plan qui répondent à des demandes de l'interface. Chaque
//! réponse redemande un affichage.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{self, Receiver, Sender};

use eframe::egui::Context;

/// Fil qui ne traite que la **dernière** demande en attente (frappe rapide,
/// sélection parcourue au clavier) et rend chaque demande avec sa réponse.
/// Une panique dans `work` donne `fallback()` ; l'état capturé par `work`
/// (cache, surligneur…) reste au fil.
pub fn latest<K, V>(
    ctx: &Context,
    fallback: fn() -> V,
    mut work: impl FnMut(&K) -> V + Send + 'static,
) -> (Sender<K>, Receiver<(K, V)>)
where
    K: Send + 'static,
    V: Send + 'static,
{
    let (requests, inbox) = mpsc::channel::<K>();
    let (outbox, results) = mpsc::channel();
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        while let Ok(mut request) = inbox.recv() {
            if let Some(newer) = inbox.try_iter().last() {
                request = newer;
            }
            let value =
                catch_unwind(AssertUnwindSafe(|| work(&request))).unwrap_or_else(|_| fallback());
            if outbox.send((request, value)).is_err() {
                break;
            }
            ctx.request_repaint();
        }
    });
    (requests, results)
}

/// Fil qui traite **toutes** les demandes, dans l'ordre, mais regroupe
/// celles qui attendent : parmi celles que `same` dit équivalentes, seule la
/// dernière est traitée.
pub fn deduplicated<R, V>(
    ctx: &Context,
    same: fn(&R, &R) -> bool,
    mut work: impl FnMut(R) -> V + Send + 'static,
) -> (Sender<R>, Receiver<V>)
where
    R: Send + 'static,
    V: Send + 'static,
{
    let (requests, inbox) = mpsc::channel::<R>();
    let (outbox, results) = mpsc::channel();
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        while let Ok(first) = inbox.recv() {
            let mut batch: Vec<R> = Vec::new();
            for request in std::iter::once(first).chain(inbox.try_iter()) {
                batch.retain(|older| !same(older, &request));
                batch.push(request);
            }
            for request in batch {
                if outbox.send(work(request)).is_err() {
                    return;
                }
                ctx.request_repaint();
            }
        }
    });
    (requests, results)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    #[test]
    fn latest_skips_outdated_requests() {
        let ctx = Context::default();
        let gate = Arc::new(Mutex::new(()));
        let held = gate.lock().unwrap();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let (requests, results) = latest(&ctx, || 0, {
            let (gate, seen) = (gate.clone(), seen.clone());
            move |&n: &u32| {
                let _wait = gate.lock().unwrap();
                seen.lock().unwrap().push(n);
                n * 10
            }
        });
        requests.send(1).unwrap();
        // Le fil est bloqué sur la première ; les suivantes s'accumulent.
        std::thread::sleep(Duration::from_millis(50));
        for n in 2..=5 {
            requests.send(n).unwrap();
        }
        drop(held);
        let timeout = Duration::from_secs(5);
        assert_eq!(results.recv_timeout(timeout).unwrap(), (1, 10));
        assert_eq!(results.recv_timeout(timeout).unwrap(), (5, 50));
        assert_eq!(*seen.lock().unwrap(), [1, 5]);
    }

    #[test]
    fn latest_survives_a_panic() {
        let ctx = Context::default();
        let (requests, results) = latest(
            &ctx,
            || None,
            |&n: &u32| {
                assert_ne!(n, 0, "panique voulue");
                Some(n)
            },
        );
        requests.send(0).unwrap();
        requests.send(3).unwrap();
        // La demande 0 a pu être sautée : on attend la réponse à 3.
        let timeout = Duration::from_secs(5);
        let answer =
            std::iter::from_fn(|| results.recv_timeout(timeout).ok()).find(|(n, _)| *n == 3);
        assert_eq!(answer, Some((3, Some(3))));
    }

    #[test]
    fn deduplicated_keeps_the_last_of_each() {
        let ctx = Context::default();
        let gate = Arc::new(Mutex::new(()));
        let held = gate.lock().unwrap();
        let (requests, results) = deduplicated(&ctx, |a: &(char, u32), b| a.0 == b.0, {
            let gate = gate.clone();
            move |r| {
                let _wait = gate.lock().unwrap();
                r
            }
        });
        requests.send(('x', 0)).unwrap();
        std::thread::sleep(Duration::from_millis(50));
        for r in [('a', 1), ('b', 1), ('a', 2)] {
            requests.send(r).unwrap();
        }
        drop(held);
        let timeout = Duration::from_secs(5);
        let got: Vec<_> = (0..3)
            .map(|_| results.recv_timeout(timeout).unwrap())
            .collect();
        assert_eq!(got, [('x', 0), ('b', 1), ('a', 2)]);
    }
}
