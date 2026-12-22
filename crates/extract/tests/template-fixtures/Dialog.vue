<script setup lang="ts">
import { formatMoney } from './money'
export function amount(n: number) { return formatMoney(n) }
</script>
<template>
  <PriceCard/><total-row/><keep-alive/>
</template>
