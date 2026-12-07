<script lang="ts">
  import { computeBunkMargin, type SimulatedSubjectRow } from "../lib/simulator";

  interface Props {
    subjects: SimulatedSubjectRow[];
    overallAttended: number;
    overallTotal: number;
    dutyLeaveCount: number;
    simulatedTotalAdded: number;
    simulateMode: boolean;
  }

  let {
    subjects,
    overallAttended,
    overallTotal,
    dutyLeaveCount,
    simulatedTotalAdded,
    simulateMode
  }: Props = $props();

  const origOverallPct = $derived(
    overallTotal > 0 ? (overallAttended / overallTotal) * 100 : 0
  );
  const simOverallTotal = $derived(overallTotal + simulatedTotalAdded);
  const simOverallPct = $derived(
    simOverallTotal > 0 ? (overallAttended / simOverallTotal) * 100 : 0
  );
  const overallMargin = $derived(computeBunkMargin(overallAttended, simOverallTotal));
  const hasSimChanges = $derived(simulatedTotalAdded > 0);

  function pctColorClass(pct: number): string {
    if (pct >= 80) return "text-[#065f46]";
    if (pct >= 75) return "text-[#92400e]";
    return "text-[#991b1b]";
  }
</script>

<section aria-labelledby="subject-summary-heading" class="space-y-3 sm:space-y-4">
  <div class="flex flex-col gap-3 sm:flex-row sm:items-end sm:justify-between">
    <div>
      <h2 id="subject-summary-heading" class="text-lg font-semibold tracking-[-0.015em] text-[#18181b]">
        Subject Attendance
      </h2>
      <p class="text-xs text-[#71717a] mt-0.5">
        Calculated with Duty Leave ({dutyLeaveCount} DL hours included)
      </p>
    </div>

    <div class="flex items-center justify-between sm:justify-start gap-4 rounded-lg border border-[#e4e4e7] bg-white px-3.5 py-2.5 sm:px-4">
      <div>
        <div class="text-[11px] font-medium text-[#71717a]">Overall</div>
        <div class="flex items-baseline gap-2 tabular-nums">
          {#if hasSimChanges}
            <span class="text-xs sm:text-sm text-[#71717a] line-through">{origOverallPct.toFixed(1)}%</span>
            <span class="text-base sm:text-lg font-semibold {pctColorClass(simOverallPct)}">
              {simOverallPct.toFixed(1)}%
            </span>
          {:else}
            <span class="text-base sm:text-lg font-semibold {pctColorClass(origOverallPct)}">
              {origOverallPct.toFixed(1)}%
            </span>
          {/if}
          <span class="text-xs text-[#52525b]">
            {overallAttended}/{simOverallTotal}
          </span>
        </div>
      </div>

      <div class="h-7 w-px bg-[#e4e4e7]"></div>

      <div class="text-xs tabular-nums text-right sm:text-left">
        {#if overallMargin.safeBunks > 0}
          <span class="text-[#065f46] font-medium">Can miss {overallMargin.safeBunks}</span>
          <span class="text-[#71717a]"> before 75%</span>
        {:else if overallMargin.classesNeeded75 > 0}
          <span class="text-[#991b1b] font-medium">Need {overallMargin.classesNeeded75}</span>
          <span class="text-[#71717a]"> for 75%</span>
        {:else}
          <span class="text-[#52525b] font-medium">At 75% threshold</span>
        {/if}
      </div>
    </div>
  </div>

  <!-- Mobile Compact Ledger (< sm): preserves all 4 fields without cramped columns -->
  <div class="sm:hidden overflow-hidden rounded-xl border border-[#e4e4e7] bg-white divide-y divide-[#e4e4e7]">
    {#each subjects as subj (subj.code)}
      {@const affected = subj.simAbsentAdded > 0}
      <div class="px-3.5 py-3 transition-colors duration-150 {affected ? 'bg-[#fef2f2]' : ''}">
        <div class="flex items-start justify-between gap-3">
          <div class="min-w-0">
            <div class="text-sm font-medium text-[#18181b] leading-snug">
              {subj.name}
            </div>
            <div class="mt-0.5 flex flex-wrap items-center gap-x-2 gap-y-0.5 text-xs text-[#71717a] tabular-nums">
              <span>{subj.code}</span>
              {#if affected}
                <span class="rounded border border-[#fecaca] bg-white px-1.5 py-0.25 text-[11px] font-medium text-[#991b1b]">
                  -{subj.simAbsentAdded} sim
                </span>
              {/if}
            </div>
          </div>

          <div class="shrink-0 text-right tabular-nums">
            {#if affected}
              <div class="text-[11px] text-[#71717a] line-through leading-none mb-0.5">
                {subj.percentage.toFixed(1)}%
              </div>
              <div class="text-base font-semibold leading-tight {pctColorClass(subj.simPercentage)}">
                {subj.simPercentage.toFixed(1)}%
              </div>
            {:else}
              <div class="text-base font-semibold leading-tight {pctColorClass(subj.percentage)}">
                {subj.percentage.toFixed(1)}%
              </div>
            {/if}
          </div>
        </div>

        <div class="mt-2 flex items-center justify-between text-xs tabular-nums">
          <div>
            {#if subj.total === 0}
              <span class="text-[#71717a]">No classes recorded</span>
            {:else if subj.safeBunks > 0}
              <span class="text-[#065f46] font-medium">+{subj.safeBunks} safe</span>
              <span class="text-[#71717a]"> before 75%</span>
            {:else if subj.classesNeeded75 > 0}
              <span class="text-[#991b1b] font-medium">Need {subj.classesNeeded75}</span>
              <span class="text-[#71717a]"> for 75%</span>
            {:else}
              <span class="text-[#92400e] font-medium">On 75% edge</span>
            {/if}
          </div>

          <div>
            {#if affected}
              <span class="text-[#71717a] line-through mr-1">{subj.attended}/{subj.total}</span>
              <span class="font-medium text-[#991b1b]">{subj.simAttended}/{subj.simTotal}</span>
            {:else}
              <span class="font-medium text-[#52525b]">{subj.attended}/{subj.total}</span>
            {/if}
          </div>
        </div>
      </div>
    {/each}
  </div>

  <!-- Desktop/Tablet Ledger Table (>= sm) -->
  <div class="hidden sm:block overflow-hidden rounded-xl border border-[#e4e4e7] bg-white">
    <div class="overflow-x-auto">
      <table class="w-full border-collapse text-left text-sm">
        <thead>
          <tr class="border-b border-[#e4e4e7] bg-[#f1f1ee] text-xs font-medium text-[#52525b]">
            <th class="px-4 py-2.5">Subject</th>
            <th class="px-4 py-2.5 text-right">Classes</th>
            <th class="px-4 py-2.5 text-right">Attendance</th>
            <th class="px-4 py-2.5 text-right">75% Margin</th>
          </tr>
        </thead>
        <tbody class="divide-y divide-[#e4e4e7]">
          {#each subjects as subj (subj.code)}
            {@const affected = subj.simAbsentAdded > 0}
            <tr
              class="transition-colors duration-150 {affected
                ? 'bg-[#fef2f2]'
                : simulateMode
                  ? 'hover:bg-[#f8f8f7]'
                  : 'hover:bg-[#f8f8f7]'}"
            >
              <td class="px-4 py-2.5">
                <div class="flex items-baseline gap-2">
                  <span class="font-medium text-[#18181b] leading-snug">{subj.name}</span>
                  {#if affected}
                    <span class="shrink-0 rounded border border-[#fecaca] bg-white px-1.5 py-0.5 text-[11px] font-medium text-[#991b1b] tabular-nums">
                      -{subj.simAbsentAdded} sim
                    </span>
                  {/if}
                </div>
                <div class="text-xs text-[#71717a] mt-0.5 tabular-nums">{subj.code}</div>
              </td>

              <td class="px-4 py-2.5 text-right tabular-nums whitespace-nowrap">
                {#if affected}
                  <span class="text-xs text-[#71717a] line-through mr-1.5">
                    {subj.attended}/{subj.total}
                  </span>
                  <span class="font-medium text-[#991b1b]">
                    {subj.simAttended}/{subj.simTotal}
                  </span>
                {:else}
                  <span class="text-[#18181b] font-medium">{subj.attended}/{subj.total}</span>
                {/if}
              </td>

              <td class="px-4 py-2.5 text-right tabular-nums whitespace-nowrap">
                {#if affected}
                  <span class="text-xs text-[#71717a] line-through mr-1.5">
                    {subj.percentage.toFixed(1)}%
                  </span>
                  <span class="font-semibold {pctColorClass(subj.simPercentage)}">
                    {subj.simPercentage.toFixed(1)}%
                  </span>
                {:else}
                  <span class="font-semibold {pctColorClass(subj.percentage)}">
                    {subj.percentage.toFixed(1)}%
                  </span>
                {/if}
              </td>

              <td class="px-4 py-2.5 text-right text-xs tabular-nums whitespace-nowrap">
                {#if subj.total === 0}
                  <span class="text-[#71717a]">—</span>
                {:else if subj.safeBunks > 0}
                  <span class="text-[#065f46]">+{subj.safeBunks} safe</span>
                {:else if subj.classesNeeded75 > 0}
                  <span class="text-[#991b1b]">need {subj.classesNeeded75}</span>
                {:else}
                  <span class="text-[#92400e]">on 75% edge</span>
                {/if}
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  </div>
</section>
