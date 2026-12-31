// Copyright (c) 2026 liweinan and QuantScript contributors / liweinan 和 QuantScript 贡献者
// SPDX-License-Identifier: MIT

//! Template bindings and portfolio isolation. / 模板参数绑定与组合隔离。

use quantscript::{
    Bar, Day, History, Market, Model, NaiveDate, Parameters, Program, Report, Simulation, Strategy,
    TEMPLATES, Universe,
};
use serde_json::json;

fn bars(day: u32) -> Day {
    [("A", 10.0), ("B", 15.0), ("C", 30.0)]
        .into_iter()
        .map(|(symbol, value)| {
            let price = value + f64::from(day);
            (
                symbol.into(),
                Bar {
                    symbol: symbol.into(),
                    date: NaiveDate::from_ymd_opt(2026, 1, day).unwrap(),
                    open: price,
                    high: price,
                    low: price,
                    close: price,
                    volume: 1000.0,
                },
            )
        })
        .collect()
}

#[test]
fn all_parameters_bind_to_executable_source() {
    for (key, template) in TEMPLATES {
        let model = Model::named(key).unwrap();
        assert_eq!(model.source(Parameters::DEFAULT), template);
        let settings = match model {
            Model::Hold => json!({}),
            Model::Ma => json!({"ma_fast":1,"ma_slow":2}),
            Model::Rsi => json!({"rsi_period":2,"rsi_buy":25.25,"rsi_sell":75.75}),
            Model::Momentum => json!({"momentum":2}),
        };
        let source = model.source(model.configure(&settings).unwrap());
        for (field, value) in settings.as_object().unwrap() {
            assert!(source.contains(&format!("let p_{field} = {value};")));
        }
        Program::compile(&source).unwrap();
    }
}

#[test]
fn subset_precedes_ranking_and_excluded_lots_are_marked_without_orders() -> Result<(), String> {
    let program =
        Program::compile("if symbol == \"C\" { return buy_percent(2.0); } top_k(price, 1)")?;
    let basket = Universe::only(["A".into(), "B".into()])?;
    let single = Universe::only(["A".into()])?;
    let mut simulation = Simulation::new(&program, Market::Us, 990.0)?;
    simulation.step_on(bars(1).into_values(), &basket)?;
    simulation.step_on(bars(2).into_values(), &basket)?;
    let before = simulation.report();
    assert_eq!(before.orders.len(), 1);
    assert_eq!(before.orders[0].symbol, "B");
    assert_eq!(before.events[0].decisions.len(), 2);
    let shares = before.holdings["B"];
    let cash = before.cash;
    simulation.step_on(bars(3).into_values(), &single)?;
    let after = simulation.report();
    assert_eq!(after.holdings["B"], shares);
    assert!(after.orders.iter().all(|order| order.side == "buy"));
    assert_eq!(after.events[1].decisions.len(), 1);
    assert_eq!(after.snapshots[2].equity, cash + shares * 18.0);
    Ok(())
}

#[test]
fn invalid_scope_is_atomic_and_template_switch_recompiles() -> Result<(), String> {
    assert!(Universe::only([]).is_err());
    assert!(Universe::only(["A".into(), "A".into()]).is_err());
    let unknown = Universe::only(["X".into()])?;
    let selected = Universe::only(["B".into()])?;
    let mut history = History::default();
    let mut report = Report::new(Market::Us, 1000.0)?;
    for index in 1..=3 {
        let day = bars(index);
        let session = history.session(&day)?;
        let params = if index == 3 {
            Model::Ma
                .configure(&json!({"ma_fast":1,"ma_slow":2}))
                .unwrap()
        } else {
            Parameters::DEFAULT
        };
        let strategy = Strategy::Native(Model::Ma, params);
        assert!(session.settle_on(&mut report, strategy, &unknown).is_err());
        assert_eq!(report.snapshots.len(), index as usize - 1);
        session.settle_on(&mut report, strategy, &selected)?;
        session.finish();
    }
    assert_eq!(report.orders.len(), 1);
    assert_eq!(report.orders[0].symbol, "B");
    assert_eq!(report.events[1].decisions["B"], "BUY MA fast > slow");
    Ok(())
}
