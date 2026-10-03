"""The knobs (design-achilles-v0.1 4, N11, N14): the first run's defaults, the presets, overrides
from the command line, and the checks that refuse settings no run can use."""

from __future__ import annotations

import json

import pytest

from phalanx_train.config import RunConfig, describe, parse_value, preset, presets


def test_the_defaults_are_the_first_runs() -> None:
    config = RunConfig()
    sp = config.selfplay
    assert (sp.full, sp.quick, sp.full_share) == (800, 100, 0.25)
    assert (sp.noise, sp.noise_weight, sp.noise_alpha, sp.noise_per_option) == (
        True,
        0.25,
        10.83,
        True,
    )
    assert (sp.noise_on_quick, sp.noise_on_picks, sp.picks_full) == (False, False, True)
    assert (sp.sample_turns, sp.purify, sp.resign) == (16, 0.05, False)
    assert (sp.c_init, sp.c_base, sp.first_play, sp.first_play_value) == (
        1.25,
        19652.0,
        "fixed",
        0.0,
    )
    assert (sp.gumbel, sp.gumbel_k, sp.gumbel_c_visit, sp.gumbel_c_scale) == (
        False,
        16,
        50.0,
        1.0,
    )
    assert (sp.gumbel_interior, sp.gumbel_noise) == (True, True)
    net = config.net
    assert (net.layers, net.width, net.heads, net.feedforward) == (6, 128, 8, 512)
    assert (net.extras, net.position) == (True, "shaw")
    loss = config.loss
    assert (loss.value, loss.moves, loss.picks) == (1.0, 1.0, 1.0)
    assert (loss.points, loss.pieces, loss.turns, loss.survival, loss.reply) == (0.15,) * 5
    train = config.train
    assert (train.batch, train.lr, train.weight_decay, train.clip) == (256, 5e-4, 1e-4, 10.0)
    assert (train.beta1, train.beta2, train.eps) == (0.9, 0.98, 1e-7)
    assert (train.warmup_factor, train.warmup_share, train.reuse) == (1 / 3, 0.05, 4.0)
    assert (train.window_start, train.window_alpha, train.window_beta) == (50_000, 0.75, 0.4)
    assert (train.snapshot_every, train.ema_decay, train.handover_minutes) == (250, 0.75, 30.0)
    assert train.checkpoint_minutes == 10.0
    assert config.ladder.rungs == [1000, 3000, 10000, 30000, 100000, 300000]
    assert (config.ladder.pairs, config.ladder.simulations) == (100, 800)
    config.check()


def test_new_runs_play_rules_v4_and_saved_runs_keep_their_own() -> None:
    # design-v4 M7: night-1's config names rules v2, so it resumes under them; a v3 run keeps v3.
    assert RunConfig().rules == "phalanx-v4"
    for saved in ("phalanx-v2", "phalanx-v3"):
        assert RunConfig.from_dict({"rules": saved}).rules == saved


def test_the_engines_keywords() -> None:
    sp = RunConfig().selfplay
    kwargs = sp.engine_kwargs()
    assert kwargs["noise_weight"] == 0.25
    assert kwargs["resign_threshold"] is None, "resignation is off"
    sp.noise = False
    sp.resign = True
    kwargs = sp.engine_kwargs()
    assert kwargs["noise_weight"] is None
    assert kwargs["resign_threshold"] == 0.9
    assert set(kwargs) == {
        "full", "quick", "full_share", "noise_weight", "noise_alpha", "noise_per_option",
        "noise_on_quick", "noise_on_picks", "picks_full", "sample_turns", "purify",
        "resign_threshold", "resign_played_out", "c_init", "c_base", "even_share", "table_limit",
        "first_play", "first_play_value", "gumbel", "gumbel_k", "gumbel_c_visit", "gumbel_c_scale",
        "gumbel_interior", "gumbel_noise", "opening_turns", "opening_temperature", "opening_share",
        "book_share",
    }  # fmt: skip
    assert kwargs["gumbel"] is False
    # The openings are off, and the book's name is the trainer's business, not the engine's.
    assert (kwargs["opening_turns"], kwargs["opening_temperature"]) == (0, 1.5)
    assert (kwargs["opening_share"], kwargs["book_share"]) == (0.5, 0.5)
    assert (sp.book, RunConfig().ladder.book) == ("", "")
    ladder = sp.ladder_kwargs()
    assert ladder == {
        "c_init": 1.25,
        "gumbel": False,
        "gumbel_k": 16,
        "gumbel_c_visit": 50.0,
        "gumbel_c_scale": 1.0,
        "gumbel_interior": True,
        "gumbel_noise": False,
    }


def test_the_presets() -> None:
    assert presets() == ["baseline", "gumbel", "strict-alphazero"]
    assert preset("baseline") == RunConfig()
    gumbel = preset("gumbel")
    assert (gumbel.preset, gumbel.selfplay.gumbel, gumbel.selfplay.noise) == ("gumbel", True, False)
    assert gumbel.selfplay.engine_kwargs()["noise_weight"] is None
    assert gumbel.net == RunConfig().net
    assert gumbel.loss == RunConfig().loss
    gumbel.check()
    assert "Gumbel" in describe("gumbel")
    strict = preset("strict-alphazero")
    assert strict.preset == "strict-alphazero"
    assert (strict.selfplay.full_share, strict.selfplay.noise_alpha) == (1.0, 0.3)
    assert strict.selfplay.noise_per_option is False
    assert strict.net.extras is False
    loss = strict.loss
    assert (loss.points, loss.pieces, loss.turns, loss.survival, loss.reply) == (0.0,) * 5
    assert (loss.value, loss.moves, loss.picks) == (1.0, 1.0, 1.0)
    assert "AlphaZero" in describe("strict-alphazero")
    with pytest.raises(ValueError, match="no preset"):
        preset("nothing")


def test_overrides_take_their_knobs_types() -> None:
    config = RunConfig().with_overrides(
        [
            "selfplay.full=400",
            "net.width=256",
            "net.extras=false",
            "train.lr=1e-3",
            "train.drops=[[1000, 0.3]]",
            "loss.reply=0",
            "seed=7",
            "rules=phalanx-custom:x",
            "selfplay.c_base=19_652",
        ]
    )
    assert (config.selfplay.full, config.net.width, config.net.extras) == (400, 256, False)
    assert (config.train.lr, config.train.drops, config.loss.reply) == (1e-3, [[1000, 0.3]], 0.0)
    assert (config.seed, config.rules, config.selfplay.c_base) == (7, "phalanx-custom:x", 19652.0)
    assert isinstance(config.loss.reply, float)
    assert RunConfig().selfplay.full == 800, "the original is untouched"


@pytest.mark.parametrize(
    ("override", "message"),
    [
        ("selfplay.fulll=4", "no knob"),
        ("nothing.full=4", "no section"),
        ("selfplay.full.more=4", "no section"),
        ("selfplay.full", "knob=value"),
        ("net.extras=maybe", "true or false"),
        ("selfplay.full=many", "invalid literal"),
        ("train.drops=5", "a JSON list"),
    ],
)
def test_bad_overrides(override: str, message: str) -> None:
    with pytest.raises(ValueError, match=message):
        RunConfig().with_overrides([override])


def test_values_parse_as_their_knobs() -> None:
    assert parse_value("on", False) is True
    assert parse_value("0", True) is False
    assert parse_value("1_000", 5) == 1000
    assert parse_value("2.5", 1.0) == 2.5
    assert parse_value("[1, 2]", []) == [1, 2]
    assert parse_value("text", "a") == "text"


def test_a_configuration_round_trips_through_json() -> None:
    config = preset("strict-alphazero").with_overrides(["train.drops=[[5, 0.5]]", "seed=3"])
    assert RunConfig.from_dict(json.loads(config.to_json())) == config


@pytest.mark.parametrize(
    ("override", "message"),
    [
        ("selfplay.full=0", "at least 1"),
        ("net.heads=3", "divide"),
        ("selfplay.full_share=1.5", "lies from 0 to 1"),
        ("net.position=rotary", "net.position"),
        ("selfplay.first_play=late", "first_play"),
        ("selfplay.noise_alpha=0", "noise_alpha"),
        ("train.drops=[[5]]", "a drop"),
        ("train.gate=true", "not built yet"),
        ("ladder.rungs=[]", "ladder.rungs"),
        ("train.window_alpha=0", "window_alpha"),
        ("selfplay.gumbel=true", "no Dirichlet noise"),
        ("selfplay.gumbel_k=0", "gumbel_k"),
        ("selfplay.gumbel_c_scale=0", "gumbel_c_scale"),
        ("selfplay.gumbel_c_visit=-1", "gumbel_c_visit"),
        ("selfplay.opening_turns=-1", "opening_turns is 0 or more"),
        ("selfplay.opening_temperature=0.0", "opening_temperature is above 0"),
        ("selfplay.opening_share=1.5", "selfplay.opening_share"),
        ("selfplay.book_share=-0.1", "selfplay.book_share"),
    ],
)
def test_settings_no_run_can_use_are_refused(override: str, message: str) -> None:
    with pytest.raises(ValueError, match=message):
        RunConfig().with_overrides([override]).check()


def test_values_of_the_wrong_type_are_refused() -> None:
    with pytest.raises(ValueError, match="whole number"):
        RunConfig.from_dict({"selfplay": {"full": 1.5}})
    with pytest.raises(ValueError, match="true or false"):
        RunConfig.from_dict({"net": {"extras": 1}})
    with pytest.raises(ValueError, match="table of knobs"):
        RunConfig.from_dict({"net": 3})
    with pytest.raises(ValueError, match="no knob"):
        RunConfig.from_dict({"colour": "red"})
