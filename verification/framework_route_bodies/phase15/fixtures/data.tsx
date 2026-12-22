import { createBrowserRouter as make } from 'react-router-dom';
import { View } from './View';
export function makeRouter() {
  return make([
    { path: '/dashboard', element: <View/> },
    { path: '/login', Component: View },
  ]);
}
