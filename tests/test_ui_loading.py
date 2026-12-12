"""HE-UI-SOURCE loading states: no Loading text, a skeleton in each loading branch, the static frame outside it."""

import json
import re
from collections import Counter
from pathlib import Path

import pytest
from conftest import commit, init
from debt import DEBT_FILE
from debt_rules import rule_lines
from ui_loading import loading_findings
from whole_project import validate_whole_project, whole_blocks

UI_PATHS = ["src/**", "app/**", "lib/**"]

REACT_SKELETON = """export function ListSkeleton({ rows }: { rows: number }) {
  return <ul aria-busy="true">{Array.from({ length: rows }, (_, row) => <li key={row} className="skeleton-row" />)}</ul>;
}
"""
FLUTTER_SCREEN = """class OrdersScreen extends ConsumerWidget {
  const OrdersScreen({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final orders = ref.watch(ordersProvider);
    return Scaffold(
      appBar: AppBar(title: const Text('Orders')),
      body: switch (orders) {
        AsyncData(:final value) => OrderList(orders: value),
        AsyncLoading() => LOADING_PART,
        _ => const OrdersError(),
      },
    );
  }
}
"""

KINDS: dict[str, tuple[dict[str, str], dict[str, str]]] = {
    "react": (
        {
            "src/pages/Orders.tsx": """import { Suspense } from "react";
import { Spinner } from "../ui/Spinner";

export function Orders({ orders, isPending }: Props) {
  return (
    <main>
      <h1>Orders</h1>
      {isPending ? <Spinner /> : <OrderRows orders={orders} />}
      <Suspense fallback={<Spinner />}>
        <OrderTotals />
      </Suspense>
    </main>
  );
}
""",
        },
        {
            "src/pages/Orders.tsx": """import { Suspense } from "react";
import { ListSkeleton } from "../ui/ListSkeleton";

export function Orders({ orders, isPending }: Props) {
  return (
    <main>
      <h1>Orders</h1>
      {isPending ? <ListSkeleton rows={5} /> : <OrderRows orders={orders} />}
      <Suspense fallback={<ListSkeleton rows={1} />}>
        <OrderTotals />
      </Suspense>
    </main>
  );
}
""",
            "src/ui/ListSkeleton.tsx": REACT_SKELETON,
        },
    ),
    "vue": (
        {
            "src/views/Orders.vue": """<template>
  <main>
    <h1>Orders</h1>
    <div v-if="loading" class="spinner" />
    <ul v-else>
      <li v-for="order in orders" :key="order.id">{{ order.name }}</li>
    </ul>
  </main>
</template>
""",
        },
        {
            "src/views/Orders.vue": """<template>
  <main>
    <h1>Orders</h1>
    <ListSkeleton v-if="loading" :rows="5" />
    <ul v-else>
      <li v-for="order in orders" :key="order.id">{{ order.name }}</li>
    </ul>
  </main>
</template>
<script setup lang="ts">
import ListSkeleton from "../ui/ListSkeleton.vue";
</script>
""",
            "src/ui/ListSkeleton.vue": """<template>
  <ul aria-busy="true"><li v-for="row in rows" :key="row" class="skeleton-row" /></ul>
</template>
""",
        },
    ),
    "svelte": (
        {
            "src/routes/Orders.svelte": """<main>
  <h1>Orders</h1>
  {#await orders}
    <div class="spinner"></div>
  {:then list}
    <ul>{#each list as order}<li>{order.name}</li>{/each}</ul>
  {/await}
</main>
""",
        },
        {
            "src/routes/Orders.svelte": """<script lang="ts">
  import ListSkeleton from "../ui/ListSkeleton.svelte";
</script>
<main>
  <h1>Orders</h1>
  {#await orders}
    <ListSkeleton rows={5} />
  {:then list}
    <ul>{#each list as order}<li>{order.name}</li>{/each}</ul>
  {/await}
</main>
""",
            "src/ui/ListSkeleton.svelte": """<ul aria-busy="true">{#each Array(5) as _}<li class="skeleton-row"></li>{/each}</ul>
""",
        },
    ),
    "next": (
        {
            "app/orders/loading.tsx": """export default function OrdersLoading() {
  return <div className="spinner" aria-busy="true" />;
}
""",
        },
        {
            "app/orders/loading.tsx": """import { ListSkeleton } from "../../src/ui/ListSkeleton";

export default function OrdersLoading() {
  return <ListSkeleton rows={5} />;
}
""",
            "src/ui/ListSkeleton.tsx": REACT_SKELETON,
        },
    ),
    "flutter": (
        {
            "lib/screens/orders_screen.dart": FLUTTER_SCREEN.replace(
                "LOADING_PART", "const Center(child: CircularProgressIndicator())"
            ),
        },
        {
            "lib/screens/orders_screen.dart": FLUTTER_SCREEN.replace(
                "LOADING_PART", "const OrderListSkeleton()"
            ),
            "lib/widgets/order_list_skeleton.dart": """class OrderListSkeleton extends StatelessWidget {
  const OrderListSkeleton({super.key});

  @override
  Widget build(BuildContext context) {
    return Skeletonizer(child: OrderList(orders: OrderList.sample));
  }
}
""",
        },
    ),
}

NO_SKELETON = "a loading branch that shows no skeleton"
TEXT = "Loading text"
FRAME = "the static frame"


def findings(files: dict[str, str]) -> list[str]:
    return loading_findings(files, sorted(files), UI_PATHS)


def kinds_of(found: list[str]) -> Counter[tuple[str, str]]:
    return Counter(
        (line.split(":", 1)[0], rule)
        for line in found
        for rule in (NO_SKELETON, TEXT, FRAME)
        if rule in line
    )


@pytest.mark.parametrize("kind", sorted(KINDS))
def test_loading_branch_needs_a_skeleton(kind: str) -> None:
    red, fixed = KINDS[kind]
    found = findings(red)
    assert {rule for _, rule in kinds_of(found)} == {NO_SKELETON}, found
    assert all(re.match(r"\S+:\d+: ", line) for line in found), found
    assert findings(fixed) == []


def test_any_skeleton_form_passes_and_nothing_fails() -> None:
    files = {
        "src/pages/Orders.tsx": """function OrdersPlaceholder() {
  return <div className="h-4 w-32 animate-pulse rounded" />;
}

export function Orders({ isLoading, orders }: Props) {
  return (
    <main>
      <h1>Orders</h1>
      {isLoading && <OrdersPlaceholder />}
      {isLoading ? <div className="order-skeleton" /> : <OrderRows orders={orders} />}
      {isLoading ? (
        <ul>
          <li className="h-4 w-48 rounded bg-muted" />
          <li className="h-4 w-32 rounded bg-muted" />
        </ul>
      ) : (
        <OrderRows orders={orders} />
      )}
    </main>
  );
}
""",
        "src/pages/Totals.tsx": """export function Totals({ isLoading, totals }: Props) {
  if (isLoading) return null;
  return (
    <main>
      <h1>Totals</h1>
      {isLoading ? null : <TotalRows totals={totals} />}
      <Suspense fallback={null}>
        <TotalChart />
      </Suspense>
      {isLoading ? <p>Please wait</p> : <TotalNotes totals={totals} />}
      {isLoading ? <div className="spinner" /> : <TotalNotes totals={totals} />}
      {isLoading ? <TotalsWaiting /> : <TotalNotes totals={totals} />}
    </main>
  );
}
""",
        "lib/widgets/order_card.dart": """class OrderCard extends StatelessWidget {
  @override
  Widget build(BuildContext context) {
    return isLoading
        ? Shimmer.fromColors(baseColor: base, highlightColor: light, child: const OrderTile())
        : const OrderTile();
  }
}
""",
    }
    assert kinds_of(findings(files)) == Counter(
        {("src/pages/Totals.tsx", NO_SKELETON): 6, ("src/pages/Totals.tsx", FRAME): 1}
    )


def test_a_loading_part_defined_in_another_file_passes_when_it_uses_a_skeleton() -> (
    None
):
    files = {
        "src/pages/Orders.tsx": """import { OrdersLoading } from "../parts/OrdersLoading";

export function Orders({ isLoading }: Props) {
  return <main><h1>Orders</h1>{isLoading ? <OrdersLoading /> : <OrderRows />}</main>;
}
""",
        "src/parts/OrdersLoading.tsx": """import { ListSkeleton } from "../ui/ListSkeleton";

export function OrdersLoading() {
  return <ListSkeleton rows={5} />;
}
""",
        "src/ui/ListSkeleton.tsx": REACT_SKELETON,
    }
    assert findings(files) == []


def test_action_states_and_other_fallbacks_are_no_loading_branch() -> None:
    files = {
        "src/pages/Refresh.tsx": """export function Refresh({ isPending, group, onRefresh }: Props) {
  if (group.kind === "pending-review") return <ReviewActions group={group} />;
  return (
    <section>
      <Button onClick={onRefresh} disabled={isPending}>
        {isPending ? <Spinner size="sm" /> : <RefreshIcon />}
      </Button>
      <Photo src={group.photo} fallback={<PhotoMissing />} />
      {group.stage === "pendingReview" ? <span className="pill">To check</span> : null}
      {group.pending === null ? null : <PendingCard pending={group.pending} />}
    </section>
  );
}
""",
        "lib/screens/save_bar.dart": """class SaveBar extends ConsumerWidget {
  @override
  Widget build(BuildContext context, WidgetRef ref) {
    ref.listen(saveProvider, (_, next) {
      switch (next) {
        case AsyncLoading():
          return;
        default:
          showDone(context);
      }
    });
    return FilledButton(
      onPressed: save,
      child: isLoading ? const CircularProgressIndicator() : const Text('Save'),
    );
  }
}
""",
    }
    assert findings(files) == []


def test_visible_loading_text_fails_and_names_pass() -> None:
    files = {
        "src/pages/Seeds.tsx": """export function Seeds({ loading, shelf, status }: Props) {
  const isLoading = status === "loading";
  // Loading text in a comment is no screen text.
  return (
    <main>
      <h1>Seeds</h1>
      <p>Loading the seed list.</p>
      <Empty title="Loading garden plots..." />
      <p>{`Loading ${shelf}.`}</p>
      <p>Still loading…</p>
      <section aria-label="Loading harvest rows" aria-busy="true"><ListSkeleton rows={2} /></section>
      <p role="status">
        Loading the seed totals.
      </p>
    </main>
  );
}
""",
        "lib/screens/beds.dart": """class Beds extends StatelessWidget {
  @override
  Widget build(BuildContext context) => const Text('Loading flower beds');
}
""",
        "lib/l10n/app_en.arb": json.dumps(
            {
                "@@locale": "en",
                "gardenLoading": "Loading the garden…",
                "@gardenLoading": {
                    "description": "Loading text shown while the garden opens"
                },
                "ordersTitle": "Orders",
            },
            indent=2,
        ),
    }
    found = [line for line in findings(files) if TEXT in line]
    assert Counter(line.split(": ", 1)[0] for line in found) == Counter(
        {
            "src/pages/Seeds.tsx:7": 1,
            "src/pages/Seeds.tsx:8": 1,
            "src/pages/Seeds.tsx:9": 1,
            "src/pages/Seeds.tsx:10": 1,
            "src/pages/Seeds.tsx:13": 1,
            "lib/screens/beds.dart:3": 1,
            "lib/l10n/app_en.arb:3": 1,
        }
    ), found


def test_loading_branch_keeps_static_frame() -> None:
    files = {
        "src/pages/Orders.tsx": """import { PageSkeleton } from "../ui/PageSkeleton";

export function Orders({ orders, isLoading }: Props) {
  if (isLoading) return <PageSkeleton />;
  return (
    <main>
      <header><h1>Orders</h1></header>
      <OrderRows orders={orders} />
    </main>
  );
}
""",
        "src/pages/Clients.tsx": """import { ListSkeleton } from "../ui/ListSkeleton";

export function Clients({ clients, isLoading }: Props) {
  if (isLoading) {
    return (
      <main>
        <header><h1>Clients</h1></header>
        <ListSkeleton rows={5} />
      </main>
    );
  }
  return (
    <main>
      <header><h1>Clients</h1></header>
      <ClientRows clients={clients} />
    </main>
  );
}
""",
        "lib/screens/orders_screen.dart": """class OrdersScreen extends StatelessWidget {
  @override
  Widget build(BuildContext context) {
    return Skeletonizer(
      enabled: loading,
      child: Scaffold(
        appBar: AppBar(title: const Text('Orders')),
        body: const OrderList(),
      ),
    );
  }
}
""",
        "src/ui/PageSkeleton.tsx": REACT_SKELETON.replace(
            "ListSkeleton", "PageSkeleton"
        ),
        "src/ui/ListSkeleton.tsx": REACT_SKELETON,
    }
    assert kinds_of(findings(files)) == Counter(
        {
            ("src/pages/Orders.tsx", FRAME): 1,
            ("lib/screens/orders_screen.dart", FRAME): 1,
        }
    )


def react_project(tmp_path: Path) -> Path:
    root = tmp_path / "app"
    init(root)
    for name, text in KINDS["react"][0].items():
        (root / name).parent.mkdir(parents=True, exist_ok=True)
        (root / name).write_text(text)
    policy: dict[str, object] = {
        "base": "main",
        "checks": ["hard-eng"],
        "ui_paths": ["src/**"],
        "ui_library": [],
        "ci_seconds": 180,
        "pre_push_seconds": 180,
        "delivery": [],
    }
    (root / "hard-eng.gates.json").write_text(json.dumps({"shipping": policy}))
    return root


def test_whole_project_reports_loading_findings(tmp_path: Path) -> None:
    with pytest.raises(ValueError) as error:
        validate_whole_project(react_project(tmp_path))
    assert f"src/pages/Orders.tsx:8: {NO_SKELETON}" in str(error.value)


def test_old_loading_findings_are_recorded_and_an_added_one_still_fails(
    tmp_path: Path,
) -> None:
    root = react_project(tmp_path)
    page = root / "src/pages/Orders.tsx"
    rules = rule_lines(root, None)
    assert any(NO_SKELETON in form for lines in rules.values() for form in lines)
    total = sum(sum(lines.values()) for lines in rules.values())
    (root / DEBT_FILE).write_text(
        json.dumps(
            {
                "version": 1,
                "gates": {},
                "rules": {key: dict(lines) for key, lines in rules.items()},
                "schedules": [{"total": total, "prs": 0}],
            }
        )
    )
    commit(root, "record old findings")
    assert not any(NO_SKELETON in block for block in whole_blocks(root))
    text = page.read_text().replace(
        "<h1>Orders</h1>", "<h1>Orders</h1>\n      <p>Loading the seed list.</p>"
    )
    page.write_text(text)
    added = {"src/pages/Orders.tsx": [(8, "      <p>Loading the seed list.</p>")]}
    blocks = whole_blocks(root, {"src/pages/Orders.tsx"}, added)
    assert any(f"src/pages/Orders.tsx:8: {TEXT}" in block for block in blocks), blocks
