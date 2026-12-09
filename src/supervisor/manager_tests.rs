use super::*;
use crate::config::Config;

/// MS-10、15：跨站建立與重新啟動共用同一個 5/s 額度；舊首站 seed 保留。
#[tokio::test(start_paused = true)]
async fn ramp_up_is_shared_across_sites_and_runtime_restarts() {
    let config = Config::parse(include_str!("../../simulator.example.toml")).unwrap();
    let base_seed = config.simulation.seed;
    let mut manager = Manager::new(config.simulation, Arc::default(), Arc::default());
    let mut sites = config.sites;
    sites[0].chargers[0].count = 1;
    sites[1].chargers[0].count = 1;
    let now = Instant::now();
    manager.create(sites.remove(0)).await.unwrap();
    assert_eq!(Instant::now() - now, Duration::ZERO);
    assert_eq!(manager.sites[0].devices[0].seed, base_seed);
    manager.create(sites.remove(0)).await.unwrap();
    assert_eq!(Instant::now() - now, Duration::from_millis(200));
    assert_ne!(
        manager.sites[0].devices[0].seed,
        manager.sites[1].devices[0].seed
    );
    manager.stop_device(0, 0).await.unwrap();
    manager.operate(0, 0, Operation::Start).await.unwrap();
    assert_eq!(Instant::now() - now, Duration::from_millis(400));
    manager.shutdown().await;
}

/// MS-02、07、09：設備意外退出不影響另一站，重啟前先回收舊工作。
#[tokio::test(start_paused = true)]
async fn stopped_external_actor_is_reported_failed_and_other_site_stays_usable() {
    let mut config = Config::parse(include_str!("../../simulator.example.toml")).unwrap();
    config.simulation.ramp_up_per_second = 1000;
    let mut manager = Manager::new(config.simulation, Arc::default(), Arc::default());
    for site in config.sites {
        manager.create(site).await.unwrap();
    }
    let first = manager.sites[0].devices[0].view.handle.clone();
    first.shutdown();
    assert_eq!(
        manager.sites[0].devices[0].view.runtime_state(),
        super::super::RuntimeState::Failed
    );
    let other = &manager.sites[1].devices[0].view.handle;
    other
        .send(crate::charger::actor::ChargerCommand::Plug(1))
        .await
        .unwrap();
    assert!(other.is_running());
    manager.operate(0, 0, Operation::Start).await.unwrap();
    assert!(!first.is_running());
    assert!(manager.sites[0].devices[0].view.handle.is_running());
    manager.shutdown().await;
}
