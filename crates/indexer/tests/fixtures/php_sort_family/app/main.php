<?php
require_once(__DIR__ . '/handlers.php');
function sort_values(array $items): array {
    /* 🧪 */ usort($items, 'cmp_items');
    return $items;
}
function sort_preserving_keys(array $items): array {
    /* 🧪 */ uasort($items, 'cmp_items');
    return $items;
}
function sort_keys(array $items): array {
    /* 🧪 */ uksort($items, 'cmp_items');
    return $items;
}
