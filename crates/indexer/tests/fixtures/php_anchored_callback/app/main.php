<?php
require_once(__DIR__ . '/handlers.php');
function sorter(array $items): array {
    /* 🧪 */ usort($items, 'cmp_items');
    return $items;
}
function label($name) { return $name; }
function control() { return label('cmp_items'); }
